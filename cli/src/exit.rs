//! The exit status of the binary.
//!
//! A program that drives the binary relies on these five statuses and on no
//! other. Each verb's help lists the ones that the verb gives.

use crate::{Error, Outcome};

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    /// 0: the verb answered, and its verdict passed.
    Answered,
    /// 1: the verb judged the store and the verdict failed (`verify` or
    /// `fsck` with findings).
    Failed,
    /// 2: the verb refused: a bad argument, or a store that cannot be read or
    /// written.
    Refused,
    /// 3: the id names no todo that the store holds.
    NoSuchTodo,
    /// 4: the store does not verify, and `--json` prints nothing from a
    /// reading that leaves objects out.
    Incomplete,
}

impl Exit {
    /// The status that this run gives.
    pub fn of(run: &Result<Outcome, Error>) -> Exit {
        match run {
            Ok(Outcome { ok: true, .. }) => Exit::Answered,
            Ok(Outcome { ok: false, .. }) => Exit::Failed,
            Err(Error::Store(_) | Error::Fpl(_) | Error::Usage(_)) => Exit::Refused,
            Err(Error::NoSuchTodo(_)) => Exit::NoSuchTodo,
            Err(Error::Incomplete(_)) => Exit::Incomplete,
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Exit::Answered => 0,
            Exit::Failed => 1,
            Exit::Refused => 2,
            Exit::NoSuchTodo => 3,
            Exit::Incomplete => 4,
        }
    }
}
