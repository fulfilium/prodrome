use std::collections::BTreeSet;
use std::fmt;

use super::{Heads, Unmet};
use prodrome_data::event::{Actor, Hash};
use prodrome_data::literal::{Datetime, ProdromeError};

/// One result of `verify` about a store (SPEC §3, "`verify`").
///
/// A finding has a kind (its variant, and for [`Finding::Unread`] the
/// variant of [`Unread`]), the names of what it is about (objects, and files
/// of the store), and a detail apart from those names. A host matches on the
/// variant to learn what happened. `Display` gives the sentence of
/// `prodrome verify`, which can quote the content of the store.
/// [`Finding::short`] gives the kind and the names alone (law 111).
#[derive(Debug, Clone, PartialEq)]
pub enum Finding {
    /// A failure of the store's own input or output: the listing of
    /// `objects/` or `quarantine/`, or a step of `fsck`. The error names a
    /// path on the host.
    Io(ProdromeError),
    /// A file of `objects/`, named like an object, that is no object.
    Unread { name: Hash, why: Unread },
    /// A file of `objects/` whose bytes hash to its name and parse as a
    /// literal (SPEC §2), and whose bytes are not the canonical print of
    /// that literal (law 1). Only the check of law 1 over a directory
    /// (`verify_prints` of the crate `prodrome-store`) reports it. A store
    /// reads such a file at its schema as the object that it parses to.
    Uncanonical(Hash),
    /// The path, within the store, of an entry of `objects/` that is not
    /// named like an object, or of a temporary file in the root.
    Garbage(String),
    /// A `HEAD` file or a `refs/` directory, which a store from before the
    /// tips were derived holds and nothing reads.
    Leftover(&'static str),
    /// A file in `quarantine/`.
    Quarantined(String),
    /// A file of the store that is local to one machine (`.heads`,
    /// `.writes`), which the store's `.gitignore` does not name, so that
    /// git can track it.
    Unignored(&'static str),
    /// A parent, or a member of a group that holds back other members,
    /// that no readable object is: absent, or unread for `why`.
    Broken { at: Hash, why: Option<Unread> },
    /// A cycle among the objects, which only a collision of SHA-256 makes.
    /// The error names an object of the cycle.
    Cycle(ProdromeError),
    /// An event that the policy does not confirm, dated before an object
    /// beneath it. `at` and `behind` are instants that the store holds.
    Dated {
        name: Hash,
        at: Datetime,
        behind: Datetime,
    },
    /// A change or a snapshot that names a genesis that this store does not
    /// hold.
    Stranger { object: Hash, genesis: Hash },
    /// An object that rests on `parent`, an object of another genesis.
    Crossing { object: Hash, parent: Hash },
    /// A change with a dep that is not a write to its entity.
    Foreign { change: Hash, dep: Hash },
    /// A change with a dep that its other dep `beneath` already rests on.
    Redundant {
        change: Hash,
        dep: Hash,
        beneath: Hash,
    },
    /// A snapshot that attests `missing`, which the store does not hold.
    Incomplete { snapshot: Hash, missing: Hash },
    /// A `Signed` whose signature does not verify.
    Forged { signed: Hash },
    /// An object whose actor has a key, and which no signature by a key of
    /// that actor proves (SPEC §5).
    Unsigned { object: Hash, actor: Actor },
    /// A write to an inflationary register whose value falls below, or
    /// beside, the reading of the writes that it rests on (SPEC §6).
    ///
    /// An append refuses such a write, so only a change built by hand
    /// contains one. `why` is the refusal of the append.
    Below { write: Hash, why: ProdromeError },
    /// A field of the event of `object` that must name an event of its
    /// schema (`Schema::references`) and names `named`, which the store
    /// does not hold, or holds as an object that is no event of the
    /// constructor that the field requires (SPEC §3). A field that may name
    /// any object is never a finding.
    ///
    /// An append refuses a held object of another kind, so only a receipt
    /// brings in a change with an [`Unmet::Mistyped`] reference.
    Unmet {
        object: Hash,
        field: String,
        named: Hash,
        why: Unmet,
    },
    /// A `.heads` file that parses and differs from the heads that the store
    /// derives (SPEC §3, "The record of heads").
    StaleHeads { recorded: Heads, derived: Heads },
    /// The manifest `index.json` is in the store's root, and it is not a
    /// JSON array of object names (SPEC §3, "The manifest"). The error says
    /// why.
    Manifest(ProdromeError),
    /// An object that `objects/` holds and the manifest does not list.
    Unlisted(Hash),
    /// A name that the manifest lists and `objects/` does not hold.
    Unheld(Hash),
}

/// A name that the history of a set of prints lacks
/// ([`crate::dag::Dag::excluded`]).
///
/// `why` says why the name is no object of the history. `resting` holds
/// every object held that rests on the name, which the history also lacks
/// (law 40).
#[derive(Debug, Clone, PartialEq)]
pub struct Excluded {
    pub name: Hash,
    pub why: Absent,
    pub resting: BTreeSet<Hash>,
}

/// Why a name is no object of a history.
#[derive(Debug, Clone, PartialEq)]
pub enum Absent {
    /// A parent that no print has.
    NotHeld,
    /// A print that is not an object.
    Unread(Unread),
    /// An object that the remote refused, in these words. The DAG holds the
    /// object and does not believe it ([`crate::dag::Dag::refuse`]).
    Refused(String),
}

/// Why a named print is not an object.
#[derive(Debug, Clone, PartialEq)]
pub enum Unread {
    Io(ProdromeError),
    /// The bytes hash to this instead.
    Tampered(Hash),
    NotText,
    Unparsed(ProdromeError),
}

impl Unread {
    /// The error that a read of the object refuses with. For a tampered
    /// file, the error names `fsck` as the remedy.
    pub fn refusal(&self, name: &Hash) -> ProdromeError {
        match self {
            Unread::Io(error) | Unread::Unparsed(error) => error.clone(),
            Unread::Tampered(computed) => ProdromeError::Store(format!(
                "object {name} hashes to {computed} — tampered or corrupt: `prodrome fsck` \
                 (`EventStore::fsck`) sets it aside so the store writes again"
            )),
            Unread::NotText => ProdromeError::Store(format!("object {name} is not UTF-8")),
        }
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Finding::Io(error) | Finding::Cycle(error) => write!(f, "{error}"),
            Finding::Unread { name, why } => match why {
                Unread::Io(_) => write!(f, "object {name} could not be read"),
                Unread::Tampered(_) => write!(
                    f,
                    "object {name} does not hash to its filename (tampered/corrupt)"
                ),
                Unread::NotText => write!(f, "object {name} failed to parse: not UTF-8"),
                Unread::Unparsed(error) => write!(f, "object {name} failed to parse: {error}"),
            },
            Finding::Uncanonical(name) => write!(
                f,
                "object {name} parses, and its bytes are not the canonical print of what it \
                 parses to (SPEC §2, law 1)"
            ),
            Finding::Garbage(file) => write!(
                f,
                "{file} is not an object: a temp an interrupted write left, or a stray (SPEC §3); \
                 delete it"
            ),
            Finding::Leftover(file) => write!(
                f,
                "{file} is left from before tips were derived (SPEC §3): nothing reads it, delete it"
            ),
            Finding::Unignored(file) => write!(
                f,
                "{file} is local to one machine, and the store's .gitignore does not name it \
                 (SPEC §3): add the line /{file}"
            ),
            Finding::Quarantined(file) => write!(
                f,
                "quarantine/{file} failed its hash and was set aside (SPEC §3): restore the \
                 object from a replica, then delete this file"
            ),
            Finding::Broken { at, why: None } => {
                write!(f, "chain broke at {at}: missing object {at}")
            }
            Finding::Broken { at, why: Some(why) } => {
                write!(f, "chain broke at {at}: {}", why.refusal(at))
            }
            Finding::Dated { name, at, behind } => write!(
                f,
                "untrusted event {name} is dated {}, behind its predecessor ({})",
                at.isoformat(),
                behind.isoformat()
            ),
            Finding::Stranger { object, genesis } => write!(
                f,
                "object {object} names genesis {genesis}, which the store does not hold as a \
                 genesis (SPEC §3)"
            ),
            Finding::Crossing { object, parent } => write!(
                f,
                "object {object} rests on {parent}, of another genesis (SPEC §3)"
            ),
            Finding::Foreign { change, dep } => write!(
                f,
                "change {change} depends on {dep}, which is not a write to its entity (SPEC §3)"
            ),
            Finding::Redundant {
                change,
                dep,
                beneath,
            } => write!(
                f,
                "change {change} depends on {dep}, which its dep {beneath} already rests on \
                 (SPEC §3)"
            ),
            Finding::Incomplete { snapshot, missing } => write!(
                f,
                "snapshot {snapshot} attests {missing}, which the store does not hold \
                 (SPEC §3)"
            ),
            Finding::Forged { signed } => write!(
                f,
                "signature {signed} does not verify under its key (SPEC §3)"
            ),
            Finding::Unsigned { object, actor } => write!(
                f,
                "object {object} is {actor}'s, who has a key, and no signature by a key of \
                 {actor}'s proves it (SPEC §5)"
            ),
            Finding::Below { write, why } => write!(
                f,
                "write {write} falls below the reading of what it rests on, which an append \
                 refuses ({why}); the reading is the greatest of all writes and does not \
                 descend (SPEC §6)"
            ),
            Finding::Unmet {
                object,
                field,
                named,
                why,
            } => write!(f, "object {object}: {} (SPEC §3)", why.explain(field, named)),
            Finding::Manifest(error) => write!(
                f,
                "index.json is no manifest of the store's objects ({error}) (SPEC §3): \
                 write it again with `prodrome manifest`"
            ),
            Finding::Unlisted(name) => write!(
                f,
                "object {name} is not listed in index.json (SPEC §3): write the manifest again \
                 with `prodrome manifest`"
            ),
            Finding::Unheld(name) => write!(
                f,
                "index.json lists {name}, and objects/ does not hold it (SPEC §3): write the \
                 manifest again with `prodrome manifest`"
            ),
            Finding::StaleHeads { recorded, derived } => write!(
                f,
                ".heads records (objects: {}, tips: {}), and the store derives (objects: {}, \
                 tips: {}): a program changed objects/ without the store (SPEC §3); call \
                 `record_heads`, or delete .heads",
                recorded.count(),
                recorded.tips().len(),
                derived.count(),
                derived.tips().len()
            ),
        }
    }
}

impl Finding {
    /// This finding as its kind and the names of what it is about, and
    /// nothing else (law 111).
    ///
    /// The short form never prints the detail of a finding: no error, no
    /// instant, no actor, no field and no count. A name is an object's
    /// name, or the path within the store of a file that the finding is
    /// about. A host prints the short form where the content of a store
    /// must not appear, such as the log of a build.
    #[must_use]
    pub fn short(&self) -> Short<'_> {
        Short(self)
    }

    /// The name of the one print that this finding reports: the print that
    /// is no object, or the object that breaks a rule of the DAG. A program
    /// that checks objects from another program reads here which of them a
    /// finding refuses.
    ///
    /// `None` for a finding about a file or a step of the store (`io`,
    /// `garbage`, `leftover`, `quarantined`, `unignored`, `stale-heads`,
    /// `manifest`, `unlisted`, `unheld`),
    /// for a cycle, and for a parent that no object is (`broken`): the
    /// objects that rest on a missing parent break no rule themselves.
    #[must_use]
    pub fn object(&self) -> Option<&Hash> {
        match self {
            Finding::Unread { name, .. }
            | Finding::Uncanonical(name)
            | Finding::Dated { name, .. } => Some(name),
            Finding::Stranger { object, .. }
            | Finding::Crossing { object, .. }
            | Finding::Unsigned { object, .. }
            | Finding::Unmet { object, .. } => Some(object),
            Finding::Foreign { change, .. } | Finding::Redundant { change, .. } => Some(change),
            Finding::Incomplete { snapshot, .. } => Some(snapshot),
            Finding::Forged { signed } => Some(signed),
            Finding::Below { write, .. } => Some(write),
            Finding::Io(_)
            | Finding::Garbage(_)
            | Finding::Leftover(_)
            | Finding::Quarantined(_)
            | Finding::Unignored(_)
            | Finding::Broken { .. }
            | Finding::Cycle(_)
            | Finding::StaleHeads { .. }
            | Finding::Manifest(_)
            | Finding::Unlisted(_)
            | Finding::Unheld(_) => None,
        }
    }
}

/// A finding printed as its kind and its names ([`Finding::short`]): the
/// kind, then each name after a space.
#[derive(Debug, Clone, Copy)]
pub struct Short<'f>(&'f Finding);

impl fmt::Display for Short<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Finding::Io(_) => f.write_str("io"),
            Finding::Unread { name, why } => {
                let kind = match why {
                    Unread::Io(_) => "unread-io",
                    Unread::Tampered(_) => "tampered",
                    Unread::NotText => "not-text",
                    Unread::Unparsed(_) => "unparsed",
                };
                write!(f, "{kind} {name}")
            }
            Finding::Uncanonical(name) => write!(f, "uncanonical {name}"),
            Finding::Garbage(file) => write!(f, "garbage {file}"),
            Finding::Leftover(file) => write!(f, "leftover {file}"),
            Finding::Quarantined(file) => write!(f, "quarantined quarantine/{file}"),
            Finding::Unignored(file) => write!(f, "unignored {file}"),
            Finding::Broken { at, .. } => write!(f, "broken {at}"),
            Finding::Cycle(_) => f.write_str("cycle"),
            Finding::Dated { name, .. } => write!(f, "dated {name}"),
            Finding::Stranger { object, genesis } => write!(f, "stranger {object} {genesis}"),
            Finding::Crossing { object, parent } => write!(f, "crossing {object} {parent}"),
            Finding::Foreign { change, dep } => write!(f, "foreign {change} {dep}"),
            Finding::Redundant {
                change,
                dep,
                beneath,
            } => write!(f, "redundant {change} {dep} {beneath}"),
            Finding::Incomplete { snapshot, missing } => {
                write!(f, "incomplete {snapshot} {missing}")
            }
            Finding::Forged { signed } => write!(f, "forged {signed}"),
            Finding::Unsigned { object, .. } => write!(f, "unsigned {object}"),
            Finding::Below { write, .. } => write!(f, "below {write}"),
            Finding::Unmet { object, named, .. } => write!(f, "unmet {object} {named}"),
            Finding::StaleHeads { .. } => f.write_str("stale-heads .heads"),
            Finding::Manifest(_) => f.write_str("manifest index.json"),
            Finding::Unlisted(name) => write!(f, "unlisted {name}"),
            Finding::Unheld(name) => write!(f, "unheld {name}"),
        }
    }
}
