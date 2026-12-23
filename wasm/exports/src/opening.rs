//! What a replica is opened on: the prints and whose word they are (SPEC §3).

use std::collections::BTreeMap;

use prodrome::event::Hash;
use prodrome::store::Sender;

use crate::wire::{parse_objects, parse_prints, Belief, ObjectIn, Print, Refusal};

/// One print, under the name that it is held by.
pub(crate) struct Offered {
    pub name: String,
    pub bytes: Vec<u8>,
    pub belief: Belief,
}

/// The input of a replica, parsed. A stranger sends texts, and the name of
/// each text is computed here. The keeper of record sends rows that state
/// names, because a husk does not hash to its name.
pub struct Opening {
    pub(crate) offered: Vec<Offered>,
    pub(crate) sender: Sender,
}

impl Opening {
    /// A JSON list of texts from a stranger.
    ///
    /// # Errors
    ///
    /// The input is not a JSON list of strings.
    pub fn stranger(prints: &str) -> Result<Opening, Refusal> {
        parse_prints(prints).map(Opening::of_prints)
    }

    /// The set of a stranger's prints, in name order.
    pub(crate) fn of_prints(prints: Vec<Print>) -> Opening {
        let set: BTreeMap<Hash, Vec<u8>> = prints
            .into_iter()
            .map(|Print(bytes)| (Hash::of_bytes(&bytes), bytes))
            .collect();
        Opening {
            offered: set
                .into_iter()
                .map(|(name, bytes)| Offered {
                    name: name.to_hex(),
                    bytes,
                    belief: Belief::Believed,
                })
                .collect(),
            sender: Sender::Stranger,
        }
    }

    /// The rows `[{hash, text, refused}]` of the keeper of record.
    ///
    /// # Errors
    ///
    /// The input is not a list of rows.
    pub fn keeper(objects: &str) -> Result<Opening, Refusal> {
        let offered = parse_objects(objects)?
            .into_iter()
            .map(|ObjectIn { hash, text, belief }| Offered {
                name: hash,
                bytes: text.into_bytes(),
                belief,
            })
            .collect();
        Ok(Opening {
            offered,
            sender: Sender::Keeper,
        })
    }
}
