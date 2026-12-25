//! How many histories a store holds, as the handle of the store says.

use std::collections::BTreeSet;
use std::fmt;

use super::memory::Printed;
use prodrome_dag::dag::Dag;
use prodrome_dag::registers::Genesis;
use prodrome_data::event::{parents_of, Envelope, Hash};
use prodrome_data::literal::ProdromeError;
use prodrome_data::schema::Schema;

/// What a handle says of its store when a program makes it, and what each
/// write and each receipt through the handle reads (SPEC §3, "One history
/// or several"). A history is the objects of one prodrome, which begin at
/// its genesis.
#[derive(Debug, Clone)]
pub enum Histories {
    /// The store holds one history, and the handle writes into it. A
    /// receipt that would begin a second one is refused.
    One,
    /// The store can hold several histories, and the handle writes into the
    /// one that `own` begins. The store does not hold `own` until the
    /// genesis arrives.
    Several { own: Hash },
}

impl Histories {
    /// The genesis that a write goes into, of `geneses`, those that the
    /// store holds.
    ///
    /// # Errors
    ///
    /// `own` not held; or, for one history, none held or several held.
    pub fn writer(&self, geneses: &BTreeSet<Hash>) -> Result<Hash, ProdromeError> {
        match self {
            Histories::Several { own } if geneses.contains(own) => Ok(*own),
            Histories::Several { own } => Err(not_received(own)),
            Histories::One => {
                let mut held = geneses.iter();
                match (held.next(), held.next()) {
                    (Some(one), None) => Ok(*one),
                    (None, _) => Err(ProdromeError::Store(
                        "the store has no genesis: if it is a copy of another store, receive \
                         that store's objects first: copy its files, `sync` from it, or take its \
                         first letter. Call `init` only to begin a new history"
                            .to_owned(),
                    )),
                    (Some(_), Some(_)) => Err(ProdromeError::Store(format!(
                        "the store holds {} geneses: name the writer's with `in_genesis`",
                        geneses.len()
                    ))),
                }
            }
        }
    }

    /// Whether the handle can begin a history in the store that holds `dag`.
    ///
    /// # Errors
    ///
    /// The store keeps an object of a history; or the handle writes into a
    /// genesis that exists, and a new history would begin at another one.
    pub fn begin<E: Schema>(&self, dag: &Dag<E>) -> Result<(), ProdromeError> {
        if let Some((_, genesis)) = kept(dag).first() {
            return Err(ProdromeError::Store(format!(
                "the store already holds objects of the genesis {}",
                genesis.to_hex()
            )));
        }
        match self {
            Histories::One => Ok(()),
            Histories::Several { own } => Err(not_received(own)),
        }
    }

    /// Whether the store that holds `dag` can take `arriving`, objects that
    /// it does not keep. Every legacy root begins the same prodrome, so a
    /// second legacy root begins no second history. A store that already
    /// holds several histories takes more objects of each of them.
    ///
    /// # Errors
    ///
    /// The store holds one history, and `arriving` begins a second one.
    pub fn admits<E: Schema>(&self, dag: &Dag<E>, arriving: &[Printed<E>]) -> Result<(), Second> {
        let Histories::One = self else { return Ok(()) };
        let mut begun = arriving
            .iter()
            .map(|(verified, _)| (verified.name(), verified.object()))
            .filter(|(_, object)| parents_of(object).is_empty())
            .map(|(name, object)| (dag.prodrome(name, object), *name))
            .peekable();
        // `kept` walks every object, and few receipts begin a history.
        if begun.peek().is_none() {
            return Ok(());
        }
        let mut held = kept(dag);
        for (key, name) in begun {
            // The name also counts: a change can name a legacy root that the
            // store lacks, and the change alone does not say that it is one.
            if held
                .iter()
                .any(|(one, genesis)| *one == key || *genesis == name)
            {
                continue;
            }
            if let Some((_, first)) = held.first() {
                return Err(Second {
                    held: *first,
                    arriving: name,
                });
            }
            held.push((key, name));
        }
        Ok(())
    }
}

/// The histories that `dag` keeps an object of, each with its genesis:
/// those of its history first, and then those of the objects that wait. An
/// object waits where the store lacks one that it rests on, for example a
/// genesis that was set aside, or the rest of a group. Its history is held,
/// although its genesis can be missing. An object that waits and names no
/// genesis stands for it. A signature that waits does not say which history
/// it belongs to.
fn kept<E: Schema>(dag: &Dag<E>) -> Vec<(Genesis, Hash)> {
    let waiting = dag
        .held()
        .filter(|(name, _)| dag.get(name).is_none())
        .filter(|(_, object)| !matches!(object, Envelope::Signed(_)))
        .map(|(name, object)| {
            let genesis = object.genesis().unwrap_or(name);
            (dag.prodrome(name, object), *genesis)
        });
    dag.geneses()
        .into_iter()
        .map(|genesis| (dag.key(&genesis), genesis))
        .chain(waiting)
        .collect()
}

/// A receipt that would give a store of one history a second one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Second {
    /// The genesis of the history that the store holds. For an empty store
    /// that two histories reach at once, the genesis of one of the two.
    pub held: Hash,
    /// The genesis that would begin the second history.
    pub arriving: Hash,
}

impl fmt::Display for Second {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the genesis {} arrives, and it begins a second history beside the one of the \
             genesis {}. The handle of the store names no genesis, so the store takes no \
             second history: nothing was taken. To make a copy of a history, receive it into \
             an empty store, and append there. To hold several histories in one store, name \
             the genesis that you write into with `in_genesis`",
            self.arriving.to_hex(),
            self.held.to_hex()
        )
    }
}

impl From<Second> for ProdromeError {
    fn from(second: Second) -> ProdromeError {
        ProdromeError::Store(second.to_string())
    }
}

/// The refusal of a write into a genesis that has not arrived.
fn not_received(own: &Hash) -> ProdromeError {
    ProdromeError::Store(format!(
        "the store holds no genesis {}, which its handle writes into: receive that genesis \
         first: copy the files of a store that holds it, `sync` from that store, or take its \
         first letter",
        own.to_hex()
    ))
}
