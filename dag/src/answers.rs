//! Answers of named pure functions, kept by the heads they read.

use std::collections::{BTreeMap, BTreeSet};

use crate::dag::Dag;
use prodrome_data::event::Hash;
use prodrome_memo::{name, Cache, Finding, Key, Lookup};

/// A question: a function and the arguments that it takes. `function` names
/// the code and everything else the function reads, such as the policy.
/// `arguments` names the arguments of this call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Question {
    /// The name of the function (see [`prodrome_memo::name`]).
    pub function: Hash,
    /// The name of the arguments.
    pub arguments: Hash,
}

/// The key of an answer: a question and the tips of the history that the
/// function read. The tips name exactly the events read, because an object's
/// name is the hash of bytes that include its parents (see
/// [`Dag::closure`]).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Asked {
    /// What was asked.
    pub question: Question,
    /// The tips of the history that the function read.
    pub heads: BTreeSet<Hash>,
}

impl Asked {
    /// The key of this answer in the one cache: the function's name, and the
    /// name of the arguments with the tips as its children.
    fn key(&self) -> Key {
        Key {
            function: self.question.function,
            argument: name(
                b"answer",
                std::iter::once(&self.question.arguments).chain(&self.heads),
            ),
        }
    }
}

/// A value and the tips of the history that it was read at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer<V> {
    /// The tips of the history that the function read.
    pub heads: BTreeSet<Hash>,
    /// The value of the function at those heads.
    pub value: V,
}

/// A table of answers. It holds each answer as one entry of a
/// [`prodrome_memo::Cache`], so an answer is a tabulation of a pure
/// function like any other entry. The table also lists the keys of each
/// question, so that a reader can find the answers to one question.
#[derive(Debug)]
pub struct Answers<V> {
    cache: Cache<Answer<V>>,
    keys: BTreeMap<Question, BTreeSet<Key>>,
}

impl<V> Default for Answers<V> {
    fn default() -> Self {
        Answers {
            cache: Cache::default(),
            keys: BTreeMap::new(),
        }
    }
}

impl<V: Clone + Eq> Answers<V> {
    /// An empty table.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Keeps `value` as the answer to `asked`.
    ///
    /// # Errors
    ///
    /// A [`Finding`] when `asked` already held a different value.
    pub fn insert(&mut self, asked: &Asked, value: V) -> Result<(), Finding> {
        let key = asked.key();
        self.keys
            .entry(asked.question)
            .or_default()
            .insert(key.clone());
        self.cache.insert(
            key,
            Answer {
                heads: asked.heads.clone(),
                value,
            },
        )
    }

    /// What the table holds for `asked`.
    pub fn get(&mut self, asked: &Asked) -> Lookup<V> {
        match self.cache.get(&asked.key()) {
            Lookup::Miss => Lookup::Miss,
            Lookup::Hit(answer) => Lookup::Hit(answer.value),
            Lookup::Finding(answers) => {
                Lookup::Finding(answers.into_iter().map(|answer| answer.value).collect())
            }
        }
    }

    /// The newest answers to `question`: each kept answer whose heads no
    /// other kept answer's history contains strictly. `dag` holds the
    /// history. Answers at incomparable heads are all newest. The result
    /// depends on the set of answers and on `dag`, and not on the order in
    /// which the answers arrived. It lists the answers in the order of their
    /// heads.
    pub fn newest<E>(&mut self, dag: &Dag<E>, question: &Question) -> Vec<Answer<V>> {
        let Some(keys) = self.keys.get(question) else {
            return Vec::new();
        };
        let kept: Vec<Answer<V>> = keys
            .iter()
            .flat_map(|key| self.cache.get(key).values())
            .collect();
        let reads: Vec<BTreeSet<Hash>> = kept
            .iter()
            .map(|answer| dag.closure(answer.heads.iter().copied()))
            .collect();
        let mut newest: Vec<Answer<V>> = kept
            .iter()
            .filter(|answer| {
                !kept.iter().zip(&reads).any(|(later, read)| {
                    later.heads != answer.heads && answer.heads.is_subset(read)
                })
            })
            .cloned()
            .collect();
        newest.sort_by(|a, b| a.heads.cmp(&b.heads));
        newest
    }
}
