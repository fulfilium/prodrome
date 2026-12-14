//! The other stores of a reading or a write: the stores that `--with` or the
//! directory form of `--as` opened (`docs/design-cli-references.md`,
//! sections 3 and 4).
//!
//! A store is named by its genesis, and a directory is only where a copy of
//! it is. So the other stores are one DAG, the union of the objects of every
//! directory, and [`Others::stores`] reads it once with [`fold::stores`].
//! Two directories that hold one genesis are one member of the set, with
//! their objects joined. No copy replaces the other.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use prodrome::composed::Composed;
use prodrome::dag::Dag;
use prodrome::event::{Hash, TodoId};
use prodrome::fold;
use prodrome::fpl::{instant_of, Prodrome, Stores};
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::reference::Todo;
use prodrome::registers;
use prodrome::sides::Sided;

use crate::findings::Findings;
use crate::{left_out, Error, Store};

/// The DAG of a store that the command line reads.
type Held = Dag<Composed<Todo>>;

/// The other stores, each directory as the command named it.
pub struct Others {
    opened: Vec<Opened>,
    union: Held,
}

/// One directory that the command opened.
struct Opened {
    /// How the command named the directory, for its messages.
    named: Opening,
    store: Store,
    dag: Arc<Held>,
}

/// How a command names a directory of another store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opening {
    /// `--with DIR`, on `list` and `show`.
    With(PathBuf),
    /// `--as DIR/TODO` or `--arg DIR/TODO`, on `add` and `revise`: the
    /// option, the text of the value, and the directory.
    As {
        flag: &'static str,
        text: String,
        dir: PathBuf,
    },
}

impl Opening {
    fn dir(&self) -> &Path {
        match self {
            Opening::With(dir) | Opening::As { dir, .. } => dir,
        }
    }

    /// The words that named the directory, as a message starts with them.
    fn words(&self) -> String {
        match self {
            Opening::With(dir) => format!("--with {}", dir.display()),
            Opening::As { flag, text, .. } => format!("{flag} {text}"),
        }
    }
}

/// The prodrome that a write to the store whose DAG is `dag` goes to: the
/// first genesis, or the legacy chain where the DAG holds none.
pub fn home(dag: &Held) -> Prodrome {
    match geneses(dag).0.into_iter().next() {
        Some(genesis) => Prodrome::Genesis(genesis),
        None => Prodrome::Legacy,
    }
}

/// The geneses of the prodromes of `dag` that a `Genesis` begins, and
/// whether the DAG holds a legacy chain, which no genesis begins.
pub fn geneses(dag: &Held) -> (BTreeSet<Hash>, Legacy) {
    let (named, roots): (BTreeSet<Hash>, BTreeSet<Hash>) = dag
        .geneses()
        .into_iter()
        .partition(|genesis| dag.key(genesis).is_some());
    let legacy = match roots.is_empty() {
        true => Legacy::NotHeld,
        false => Legacy::Held,
    };
    (named, legacy)
}

/// Whether a DAG holds a legacy chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Legacy {
    NotHeld,
    Held,
}

/// A genesis as a reader prints it: its first 8 characters and `…`.
pub use prodrome::words::short;

impl Others {
    /// No other store.
    pub fn none() -> Others {
        Others {
            opened: Vec::new(),
            union: Dag::from_iter(std::iter::empty()),
        }
    }

    /// No other store opened.
    pub fn is_empty(&self) -> bool {
        self.opened.is_empty()
    }

    /// Open `dir` for `--with`, under `policy`, beside the store whose
    /// geneses are `home`.
    ///
    /// # Errors
    ///
    /// A directory that is no store, a legacy chain, and a store that holds
    /// a genesis of `home`: two copies of one store read together would
    /// change the rows of `--store`.
    pub fn with(
        &mut self,
        dir: PathBuf,
        home: &BTreeSet<Hash>,
        policy: &Untrusted,
    ) -> Result<(), Error> {
        let named = Opening::With(dir);
        let (geneses, dag) = open(&named, policy)?;
        if let Some(genesis) = geneses.intersection(home).next() {
            return Err(Error::usage(format!(
                "{}: the directory holds a copy of the store {} of --store, and a copy read beside --store would change its rows; to read the two copies together, sync them into one store first",
                named.words(),
                short(genesis)
            )));
        }
        self.add(named, dag, policy)?;
        Ok(())
    }

    /// Open `dir` for the value `text` of `flag`, `--as` or `--arg`, which
    /// names the todo
    /// `todo` of the store in `dir`, beside the store whose geneses are
    /// `home`. It answers the genesis of the one prodrome of `dir` that
    /// holds an event of `todo`.
    ///
    /// # Errors
    ///
    /// A directory that is no store; a legacy chain; the store of the write
    /// itself; a store that leaves objects out, as a write refuses one; and
    /// a store with no prodrome that holds `todo`, or with two.
    pub fn priced_as(
        &mut self,
        flag: &'static str,
        text: &str,
        dir: PathBuf,
        todo: &TodoId,
        home: &BTreeSet<Hash>,
        policy: &Untrusted,
    ) -> Result<Hash, Error> {
        let named = Opening::As {
            flag,
            text: text.to_owned(),
            dir,
        };
        let words = named.words();
        let shown = named.dir().display().to_string();
        let (geneses, dag) = open(&named, policy)?;
        if !geneses.is_disjoint(home) {
            return Err(Error::usage(format!(
                "{words}: this is the store you write to; write {flag} {todo}"
            )));
        }
        let left = left_out(&dag);
        if !left.is_empty() {
            return Err(Error::usage(format!(
                "{words}: the store at {shown} leaves objects out, so it cannot say which todos it holds: {}",
                left.join("; ")
            )));
        }
        let (nodes, _) = Composed::sides(dag.nodes()?);
        let folded = registers::fold(&nodes);
        let holding: Vec<Hash> = folded
            .prodromes()
            .iter()
            .filter(|(_, prodrome)| prodrome.get(todo).is_some_and(|stream| !stream.is_empty()))
            .filter_map(|(genesis, _)| *genesis)
            .collect();
        let genesis = match &holding[..] {
            [one] => *one,
            [] => {
                return Err(Error::usage(format!(
                    "{words}: the store at {shown} holds no todo {todo}; give {flag} a todo that `prodrome list --store {shown}` shows"
                )))
            }
            [first, second, ..] => {
                return Err(Error::usage(format!(
                    "{words}: two stores at {shown} hold a todo {todo}, with the geneses {} and {}; name one by its genesis: {flag} {}/{todo} or {flag} {}/{todo}",
                    first.to_hex(),
                    second.to_hex(),
                    first.to_hex(),
                    second.to_hex()
                )))
            }
        };
        self.add(named, dag, policy)?;
        Ok(genesis)
    }

    /// Add the store of `dag` to the union.
    fn add(&mut self, named: Opening, dag: Arc<Held>, policy: &Untrusted) -> Result<(), Error> {
        self.union.extend(
            dag.objects()
                .iter()
                .map(|(name, object)| (*name, object.clone())),
        );
        let store = crate::open(named.dir(), policy.clone())?;
        self.opened.push(Opened { named, store, dag });
        Ok(())
    }

    /// The geneses of every store opened.
    pub fn geneses(&self) -> BTreeSet<Hash> {
        self.opened
            .iter()
            .flat_map(|opened| geneses(&opened.dag).0)
            .collect()
    }

    /// The set of the other stores at `at` under `policy`: [`fold::stores`]
    /// over the todo side of the union of their objects, with the bodies of
    /// its `Defined` events.
    ///
    /// # Errors
    ///
    /// Where a function of a todo cannot be built.
    pub fn stores(&self, at: Datetime, policy: &Untrusted) -> Result<Stores, Error> {
        let (nodes, bodies) = Composed::sides(self.union.nodes()?);
        Ok(fold::stores(
            &registers::fold(&nodes),
            &bodies,
            instant_of(at),
            policy,
        )?)
    }

    /// The objects of the todo side of the union of every store opened.
    ///
    /// # Errors
    ///
    /// A union whose history has a cycle, which only a hash collision makes.
    pub fn todos(
        &self,
    ) -> Result<Vec<prodrome::registers::Node<prodrome::event::TodoEvent<Todo>>>, Error> {
        Ok(Composed::sides(self.union.nodes()?).0)
    }

    /// What the reading of each store opened leaves out, one line each, with
    /// the words that named the store.
    pub fn left_out(&self) -> Vec<String> {
        self.opened
            .iter()
            .flat_map(|opened| {
                let words = opened.named.words();
                left_out(&opened.dag)
                    .into_iter()
                    .map(move |line| format!("{words}: {line}"))
            })
            .collect()
    }

    /// Succeeds when every store opened verifies.
    ///
    /// # Errors
    ///
    /// The findings of the first store that does not verify, with its
    /// directory.
    pub fn verified(&self) -> Result<(), Error> {
        for opened in &self.opened {
            if let Some(found) = Findings::of(opened.store.verify()) {
                return Err(Error::Unverified(
                    crate::Of::With(opened.named.dir().to_path_buf()),
                    found,
                ));
            }
        }
        Ok(())
    }
}

/// Open the directory of `named` under `policy`: its geneses and its DAG.
///
/// # Errors
///
/// The command refuses, and writes nothing: a directory with no
/// `objects/`, a store that cannot be read, and a legacy chain, which no
/// reference can name.
fn open(named: &Opening, policy: &Untrusted) -> Result<(BTreeSet<Hash>, Arc<Held>), Error> {
    let dir = named.dir();
    let words = named.words();
    if !dir.join("objects").is_dir() {
        let hint = match named {
            Opening::As { .. } if short_hex(dir) => {
                "; to name a store by its genesis, type all 64 characters"
            }
            Opening::As { .. } | Opening::With(_) => "",
        };
        return Err(Error::usage(format!(
            "{words}: {} is not a store, because it holds no objects/ directory; give the directory of a store, as --store takes it{hint}",
            dir.display()
        )));
    }
    let dag = crate::open(dir, policy.clone())?.dag()?;
    let (geneses, legacy) = geneses(&dag);
    if legacy == Legacy::Held {
        return Err(Error::usage(format!(
            "{words}: the store at {} is a legacy chain, and a reference names a store by its genesis, which a legacy chain does not have",
            dir.display()
        )));
    }
    Ok((geneses, dag))
}

/// Whether the name of `dir` is 1 to 63 lowercase hex characters, which a
/// person can type for a prefix of a genesis.
fn short_hex(dir: &Path) -> bool {
    let text = dir.as_os_str().to_string_lossy();
    (1..64).contains(&text.len()) && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
