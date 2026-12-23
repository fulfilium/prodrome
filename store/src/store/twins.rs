//! The held objects whose events are about one entity at one instant,
//! grouped by what their events print: the candidates of an append's twin
//! check (SPEC §3).
//!
//! Two events are twins when they print the same, and two prints are the
//! same when their SHA-256 digests are the same ([`event_id`]), as two
//! objects are the same when their names are. A [`Memory`](super::memory)
//! asks this index for the twins of an event. The index prints each held
//! event once, the first time a check needs it, and keeps the digest. A
//! store on disk and a store in memory both place objects through a
//! `Memory`, so this is the one place that holds the rule.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_dag::dag::Dag;
use prodrome_data::event::{event_id, Envelope, Hash};
use prodrome_data::literal::Datetime;
use prodrome_data::schema::Schema;

/// The objects held under each entity and instant, and what each prints.
#[derive(Clone)]
pub struct Twins<E: Schema> {
    buckets: BTreeMap<(E::Key, Datetime), Bucket>,
}

/// The objects of one entity and instant: those whose event is printed, by
/// the digest of the print, and those whose event no check has printed yet.
#[derive(Clone, Default)]
struct Bucket {
    printed: BTreeMap<Hash, BTreeSet<Hash>>,
    unprinted: BTreeSet<Hash>,
}

impl<E: Schema> Twins<E> {
    pub fn new() -> Twins<E> {
        Twins {
            buckets: BTreeMap::new(),
        }
    }

    /// The index of every object that `dag` holds, with nothing printed.
    pub fn of(dag: &Dag<E>) -> Twins<E> {
        let mut twins = Twins::new();
        for (name, event) in dag
            .objects()
            .iter()
            .filter_map(|(name, object)| Some((name, object.event()?)))
        {
            twins.insert(event, *name);
        }
        twins
    }

    /// Hold `name`, the object of `event`.
    pub fn insert(&mut self, event: &E, name: Hash) {
        self.buckets
            .entry((event.key().clone(), event.at()))
            .or_default()
            .unprinted
            .insert(name);
    }

    /// Forget `name`, the object of `event`.
    pub fn remove(&mut self, event: &E, name: &Hash) {
        if let Some(bucket) = self.buckets.get_mut(&(event.key().clone(), event.at())) {
            bucket.unprinted.remove(name);
            bucket.printed.retain(|_, names| {
                names.remove(name);
                !names.is_empty()
            });
        }
    }

    /// The objects in the history of `dag` whose event prints as `event`
    /// does. An object waiting outside the history is not among them.
    pub fn of_event(&mut self, dag: &Dag<E>, event: &E) -> BTreeSet<Hash> {
        let Some(bucket) = self.buckets.get_mut(&(event.key().clone(), event.at())) else {
            return BTreeSet::new();
        };
        let ready = std::mem::take(&mut bucket.unprinted);
        for name in ready {
            match dag.get(&name).and_then(Envelope::event) {
                Some(held) => {
                    bucket
                        .printed
                        .entry(event_id(held))
                        .or_default()
                        .insert(name);
                }
                None => {
                    bucket.unprinted.insert(name);
                }
            }
        }
        bucket
            .printed
            .get(&event_id(event))
            .into_iter()
            .flatten()
            .filter(|name| dag.get(name).is_some())
            .cloned()
            .collect()
    }
}
