//! An overlay (design §6.1; SPEC §3, "An overlay").

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard};

use super::histories::Histories;
use super::memory::{self, Memory, Verified};
use super::replica::{accept, Held, Replica};
use crate::store::Sender;
use prodrome_dag::dag::Dag;
use prodrome_data::event::Hash;
use prodrome_data::literal::ProdromeError;
use prodrome_data::schema::Schema;

/// A replica over `base`: it holds what it appends or receives (its own
/// objects) in memory, and reads `own ∪ base`; its own objects reach `base`
/// only by [`Overlay::flush`] or [`Overlay::accept`].
#[derive(Debug)]
pub struct Overlay<E: Schema, B> {
    base: B,
    layer: Mutex<Layer<E>>,
    histories: Histories,
}

#[derive(Debug)]
struct Layer<E: Schema> {
    /// `own ∪ base`, as of `under`.
    union: Memory<E>,
    /// The base's objects the union was taken over.
    under: Option<Arc<Dag<E>>>,
    /// What this overlay appended or received, each with its print.
    own: BTreeMap<Hash, Vec<u8>>,
}

impl<E: Schema, B: Replica<E>> Overlay<E, B> {
    /// An overlay over `base` that holds nothing of its own.
    pub fn new(base: B) -> Overlay<E, B> {
        Overlay {
            base,
            layer: Mutex::new(Layer {
                union: Memory::empty(),
                under: None,
                own: BTreeMap::new(),
            }),
            histories: Histories::One,
        }
    }

    /// This overlay, writing into the prodrome that `genesis` begins. The handle
    /// says with it that the store can hold several histories, so a receipt
    /// can begin another one. A handle that names no genesis says that the
    /// store holds one history (SPEC §3, "One history or several"): it writes
    /// into the only genesis, and it refuses a receipt that begins a second
    /// history.
    #[must_use]
    pub fn in_genesis(self, genesis: Hash) -> Overlay<E, B> {
        Overlay {
            histories: Histories::Several { own: genesis },
            ..self
        }
    }

    pub fn base(&self) -> &B {
        &self.base
    }

    /// `sync(self, base)`, [`Overlay::accept`] with everything chosen;
    /// answers what the base took.
    ///
    /// # Errors
    ///
    /// [`Overlay::accept`]'s; the base takes nothing then, and a flush again
    /// completes.
    pub fn flush(&self) -> Result<Vec<Hash>, ProdromeError> {
        self.accept(self.tips()?)
    }

    /// [`accept`] from this overlay into its base (design §6.3); answers
    /// what the base took, parents first.
    ///
    /// What is not chosen stays this overlay's own, and a later flush takes
    /// it. The base takes the overlay's husks as its keeper's
    /// ([`Sender::Keeper`]), because the overlay took each one from a keeper
    /// of its own.
    ///
    /// # Errors
    ///
    /// [`accept`]'s, a chosen name this overlay does not hold among them;
    /// the base takes nothing then.
    pub fn accept(&self, chosen: BTreeSet<Hash>) -> Result<Vec<Hash>, ProdromeError> {
        accept(self, &self.base, chosen, Sender::Keeper)
    }

    fn lock(&self) -> MutexGuard<'_, Layer<E>> {
        self.layer
            .lock()
            .expect("an overlay outlives no panic while it is held")
    }

    /// The layer, its union level with the base as the base reads now.
    fn layer(&self) -> Result<MutexGuard<'_, Layer<E>>, ProdromeError> {
        let Held { dag, folded, .. } = self.base.held()?;
        let mut layer = self.lock();
        if layer
            .under
            .as_ref()
            .is_none_or(|under| !Arc::ptr_eq(under, &dag))
        {
            let mut union = Memory::over(dag.clone(), folded);
            let mut own = Vec::new();
            for (name, print) in layer.own.iter().filter(|(name, _)| !union.holds(name)) {
                own.push((
                    Verified::read(self.base.schema(), name, print, Sender::Keeper)
                        .map_err(|why| why.refusal(name))?,
                    None,
                ));
            }
            union.admit(&[], own);
            layer.union = union;
            layer.under = Some(dag);
        }
        Ok(layer)
    }
}

impl<E: Schema, B: Replica<E>> Replica<E> for Overlay<E, B> {
    /// The base's: an overlay reads the union, so it parses as its base.
    fn schema(&self) -> &E::Vocabulary {
        self.base.schema()
    }

    fn held(&self) -> Result<Held<E>, ProdromeError> {
        let mut layer = self.layer()?;
        let folded = layer.union.folded()?.clone();
        Ok(Held {
            dag: layer.union.dag().clone(),
            folded,
            tips: layer.union.tips(),
        })
    }

    fn tips(&self) -> Result<BTreeSet<Hash>, ProdromeError> {
        Ok(self.layer()?.union.tips())
    }

    /// The print the union reads under `name`. Where the base keeps a
    /// print under the name that reads as an object, whole or husk, it is
    /// the base's: a husk of the overlay's own whole hides the whole, and a
    /// dropped part is never answered again (SPEC §3). Elsewhere (the base
    /// lacks the name, or its print there is no object) it is the
    /// overlay's own. The base's print is read as it is now, whatever the
    /// overlay read before.
    ///
    /// A print that hashes to its name is the whole print of an object,
    /// because the base places a print only after it parses; the overlay
    /// answers it without a parse, and the receiver parses it. Only a print
    /// that does not hash to its name is parsed here, to tell a husk from a
    /// damaged file. Never waits on the base's lock: a flush reads it while
    /// the base holds its lock.
    fn kept(&self, name: &Hash) -> Option<Vec<u8>> {
        self.base
            .kept(name)
            .filter(|print| {
                Hash::of_bytes(print) == *name
                    || Verified::<E>::read(self.base.schema(), name, print, Sender::Keeper).is_ok()
            })
            .or_else(|| self.lock().own.get(name).cloned())
    }

    fn append(&self, event: E) -> Result<Hash, ProdromeError> {
        let mut layer = self.layer()?;
        let (name, sealed) = layer.union.change(&self.histories, event)?;
        if let Some((verified, print)) = sealed {
            layer.own.insert(name, print);
            layer.union.admit(&[], vec![(verified, None)]);
        }
        Ok(name)
    }

    /// Walked over the union as it read when it began, without the lock, as
    /// [`super::MemoryStore`] walks.
    fn receive(
        &self,
        seeds: BTreeSet<Hash>,
        print_of: &dyn Fn(&Hash) -> Option<Vec<u8>>,
        sender: Sender,
    ) -> Result<Vec<Hash>, ProdromeError> {
        // The walk's copy of the DAG ends with the walk, as in
        // `MemoryStore::receive`.
        let taken = {
            let dag = self.layer()?.union.dag().clone();
            memory::receive(
                self.schema(),
                |name| dag.get(name).is_some(),
                seeds,
                print_of,
                sender,
            )?
        };
        let mut layer = self.lock();
        let taken = layer.union.unkept(taken);
        layer.union.admits(&self.histories, &taken)?;
        let mut names = Vec::new();
        let mut fresh = Vec::new();
        for (verified, print) in taken {
            names.push(*verified.name());
            layer.own.insert(*verified.name(), print);
            fresh.push((verified, None));
        }
        layer.union.admit(&[], fresh);
        Ok(names)
    }
}
