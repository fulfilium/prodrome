//! A replica in memory (design §6.1), as a page holds one.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard};

use super::histories::Histories;
use super::memory::{self, Memory, Printed};
use super::replica::{Held, Replica};
use crate::store::Sender;
use prodrome_data::event::Hash;
use prodrome_data::literal::ProdromeError;
use prodrome_data::schema::Schema;

/// A replica that holds its objects and their prints in memory (SPEC §3,
/// "A replica").
///
/// It holds no lock that another writer takes, so it makes only monotone
/// writes, and they reach a store of record by [`super::sync`].
#[derive(Debug)]
pub struct MemoryStore<E: Schema> {
    schema: E::Vocabulary,
    objects: Mutex<Objects<E>>,
    histories: Histories,
}

#[derive(Debug, Clone)]
struct Objects<E: Schema> {
    memory: Memory<E>,
    prints: BTreeMap<Hash, Vec<u8>>,
}

impl<E: Schema> Objects<E> {
    /// Hold `taken`, and answer their names.
    fn take(&mut self, taken: Vec<Printed<E>>) -> Vec<Hash> {
        let mut names = Vec::new();
        let mut fresh = Vec::new();
        for (verified, print) in taken {
            names.push(*verified.name());
            self.prints.insert(*verified.name(), print);
            fresh.push((verified, None));
        }
        self.memory.admit(&[], fresh);
        names
    }
}

/// A store is a value: a clone holds the same objects, under the same prints,
/// and writes into the same genesis, and a write to either is not seen by the
/// other. It reads no print again. It copies the prints and the indexes over
/// the objects, and it shares the DAG and the fold until a write.
impl<E: Schema> Clone for MemoryStore<E> {
    fn clone(&self) -> MemoryStore<E> {
        MemoryStore {
            schema: self.schema.clone(),
            objects: Mutex::new(self.objects().clone()),
            histories: self.histories.clone(),
        }
    }
}

impl<E: Schema<Vocabulary: Default>> Default for MemoryStore<E> {
    fn default() -> Self {
        MemoryStore::at(E::Vocabulary::default())
    }
}

impl<E: Schema> MemoryStore<E> {
    /// A store in memory that holds nothing, opened at the schema `schema`.
    pub fn at(schema: E::Vocabulary) -> Self {
        MemoryStore {
            schema,
            objects: Mutex::new(Objects {
                memory: Memory::empty(),
                prints: BTreeMap::new(),
            }),
            histories: Histories::One,
        }
    }

    /// For this library's own code; no promise.
    /// A store over the objects that a caller holds already: `tips` and
    /// everything that they rest on, read from `print_of` as their keeper's.
    /// As where [`super::EventStore::at`] opens a directory, nothing is
    /// received, so the objects can be of several histories.
    ///
    /// # Errors
    ///
    /// A name with no print, or a print that is no object at `schema`.
    #[doc(hidden)]
    pub fn over(
        schema: E::Vocabulary,
        tips: BTreeSet<Hash>,
        print_of: impl Fn(&Hash) -> Option<Vec<u8>>,
    ) -> Result<Self, ProdromeError> {
        let store = MemoryStore::at(schema);
        let held = memory::receive(&store.schema, |_| false, tips, print_of, Sender::Keeper)?;
        store.objects().take(held);
        Ok(store)
    }

    /// This store, writing into the prodrome that `genesis` begins, and able to
    /// hold several histories, as [`super::EventStore::in_genesis`] says.
    #[must_use]
    pub fn in_genesis(self, genesis: Hash) -> MemoryStore<E> {
        MemoryStore {
            histories: Histories::Several { own: genesis },
            ..self
        }
    }

    /// Write a `Snapshot` of the writer's prodrome, or answer the last one
    /// where nothing is new since it, as [`super::EventStore::snapshot`]
    /// does over the same objects (SPEC §3, "`snapshot()`").
    ///
    /// # Errors
    ///
    /// A genesis that is not held, none held, or several and none chosen.
    pub fn snapshot(&self) -> Result<Hash, ProdromeError> {
        self.write(|memory, histories| memory.snapshot(histories))
    }

    /// One write of this store's own: `decide` names it on what is held,
    /// and gives the object to keep and admit where it is new.
    fn write(
        &self,
        decide: impl FnOnce(
            &mut Memory<E>,
            &Histories,
        ) -> Result<(Hash, Option<Printed<E>>), ProdromeError>,
    ) -> Result<Hash, ProdromeError> {
        let mut objects = self.objects();
        let (name, sealed) = decide(&mut objects.memory, &self.histories)?;
        if let Some((verified, print)) = sealed {
            objects.prints.insert(name, print);
            objects.memory.admit(&[], vec![(verified, None)]);
        }
        Ok(name)
    }

    /// The objects. A panic while they were held may have left them half
    /// admitted, and there is no directory to read them again from.
    fn objects(&self) -> MutexGuard<'_, Objects<E>> {
        self.objects
            .lock()
            .expect("a store in memory outlives no panic while it is held")
    }
}

impl<E: Schema> Replica<E> for MemoryStore<E> {
    fn schema(&self) -> &E::Vocabulary {
        &self.schema
    }

    fn held(&self) -> Result<Held<E>, ProdromeError> {
        let mut objects = self.objects();
        let folded = objects.memory.folded()?.clone();
        Ok(Held {
            dag: objects.memory.dag().clone(),
            folded,
            tips: objects.memory.tips(),
        })
    }

    fn tips(&self) -> Result<BTreeSet<Hash>, ProdromeError> {
        Ok(self.objects().memory.tips())
    }

    fn kept(&self, name: &Hash) -> Option<Vec<u8>> {
        self.objects().prints.get(name).cloned()
    }

    fn append(&self, event: E) -> Result<Hash, ProdromeError> {
        self.write(|memory, histories| memory.change(histories, event))
    }

    /// Walked without the lock, over what was held when it began, so a
    /// `print_of` that reads this store again does not wait on it; what
    /// another receipt took meanwhile is not taken twice.
    fn receive(
        &self,
        seeds: BTreeSet<Hash>,
        print_of: &dyn Fn(&Hash) -> Option<Vec<u8>>,
        sender: Sender,
    ) -> Result<Vec<Hash>, ProdromeError> {
        // The walk's copy of the DAG ends with the walk, so that `admit`
        // changes the DAG in place and does not copy it.
        let taken = {
            let dag = self.objects().memory.dag().clone();
            memory::receive(
                &self.schema,
                |name| dag.get(name).is_some(),
                seeds,
                print_of,
                sender,
            )?
        };
        let mut objects = self.objects();
        let taken = objects.memory.unkept(taken);
        self.histories.admits(objects.memory.dag(), &taken)?;
        Ok(objects.take(taken))
    }
}
