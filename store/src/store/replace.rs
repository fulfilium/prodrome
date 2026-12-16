//! A replacement under the lock: new objects placed, and the files of the
//! objects that they replace removed (SPEC §3, "Rewrite").

use std::fs;

use super::decision::Decision;
use super::memory::Printed;
use super::sync_dir;
use prodrome_dag::policy::Policy;
use prodrome_data::event::Hash;
use prodrome_data::literal::ProdromeError;
use prodrome_data::schema::Schema;

impl<E: Schema, Pol: Policy<E>> Decision<'_, E, Pol> {
    /// Place `placed`, parents first, and then remove the file of each name
    /// of `gone`, which the caller gives children first.
    ///
    /// The order keeps the store whole at every step. After the placement,
    /// the store holds the old objects and the new ones, and each is a
    /// down-set. Each removal leaves the old objects that remain a down-set,
    /// because no object that rests on a removed name is still there. A stop
    /// at any step leaves a store that reads as the union of the two, and
    /// the same call again finishes the work.
    ///
    /// # Errors
    ///
    /// The placement's, or a file not removed. The files removed before it
    /// are gone, and the memory is as a cold read of the files reads it.
    pub(crate) fn replace(
        &mut self,
        placed: Vec<Printed<E>>,
        gone: &[Hash],
    ) -> Result<(), ProdromeError> {
        self.place(placed)?;
        if gone.is_empty() {
            return Ok(());
        }
        let removal = self.record.remove(&self.store.root)?;
        self.record = removal.placing();
        let (done, removed) = self.remove_files(gone);
        self.memory.admit(&gone[..done], Vec::new());
        match removed.and_then(|()| sync_dir(&self.store.objects_dir())) {
            Ok(()) => {
                self.record = removal.placed();
                Ok(())
            }
            Err(why) => {
                // The hold keeps no mark, so the next decision lists.
                self.level = super::Level::Behind;
                Err(why)
            }
        }
    }

    /// Remove the file of each name in turn, and answer how many are gone,
    /// and whether the rest followed. A file that is not there is gone
    /// already.
    fn remove_files(&self, names: &[Hash]) -> (usize, Result<(), ProdromeError>) {
        for (done, name) in names.iter().enumerate() {
            let path = self.store.object_path(name);
            match fs::remove_file(&path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return (done, Err(ProdromeError::io(&path, &error))),
            }
        }
        (names.len(), Ok(()))
    }
}
