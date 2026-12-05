//! An erasure: the key destroyed, and then the changes that only it opened husked (SPEC §3, "A
//! sealed slot").

use prodrome_dag::policy::Policy;
use prodrome_data::event::Hash;
use prodrome_data::husk::Husking;
use prodrome_data::literal::ProdromeError;
use prodrome_store::store::EventStore;

use crate::keyring::Keyring;

/// Destroy the key `name` in `keyring`, and then husk in `store` each change that
/// [`Keyring::erasable`] names. Answers the names husked.
///
/// The key is destroyed first. So a stop after the first step leaves cipher text that no key of
/// this holder opens, and a second `erase` husks it. A stop in the second step leaves each file
/// whole or husked (law 75). The history keeps every name, and `verify` stays clean (law 142).
///
/// # Errors
///
/// The store's history not read, or a husk not written: the files replaced before it are husks.
pub fn erase<E, Pol>(
    store: &EventStore<E, Pol>,
    keyring: &mut Keyring,
    name: &Hash,
) -> Result<Vec<Hash>, ProdromeError>
where
    E: Husking<Seal = Hash>,
    Pol: Policy<E>,
{
    keyring.destroy(name);
    let erasable = keyring.erasable(&*store.dag()?, name);
    store.husk(erasable)
}
