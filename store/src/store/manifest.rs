//! The manifest of a store: the file `root/index.json` (SPEC §3).
//!
//! The manifest lists the name of every object that `objects/` holds, as a
//! JSON array of strings. A host that cannot list a directory, such as a
//! static file host, serves the manifest, so that a program that reads the
//! store from the host (the viewer) knows which files to fetch.
//! [`super::EventStore::manifest`] writes it, and `verify` compares it with
//! `objects/`.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use prodrome_dag::dag::Finding;
use prodrome_data::event::Hash;
use prodrome_data::literal::ProdromeError;

/// The manifest's file name in the store's root.
pub(super) const FILE: &str = "index.json";

/// What the file `index.json` of a store's root holds.
#[derive(Debug, PartialEq)]
pub(super) enum Manifest {
    /// There is no such file, so nothing lists the store's objects.
    Absent,
    /// The names of the file's array, as a set. The order and the repeats
    /// of the array carry no meaning.
    Listed(BTreeSet<Hash>),
    /// The file is there, and it is not a JSON array of object names.
    Unread(ProdromeError),
}

impl Manifest {
    /// The manifest in `root`.
    pub(super) fn read(root: &Path) -> Manifest {
        let path = root.join(FILE);
        match fs::read_to_string(&path) {
            Ok(text) => parse(&text).map_or_else(Manifest::Unread, Manifest::Listed),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Manifest::Absent,
            Err(error) => Manifest::Unread(ProdromeError::io(&path, &error)),
        }
    }

    /// The findings of the manifest against `held`, the names of the files
    /// in `objects/`: the objects it does not list, in order, then the
    /// names it lists that `objects/` lacks, in order. None for a store
    /// with no manifest.
    pub(super) fn findings(self, held: &BTreeSet<Hash>) -> Vec<Finding> {
        match self {
            Manifest::Absent => Vec::new(),
            Manifest::Unread(error) => vec![Finding::Manifest(error)],
            Manifest::Listed(listed) => held
                .difference(&listed)
                .cloned()
                .map(Finding::Unlisted)
                .chain(listed.difference(held).cloned().map(Finding::Unheld))
                .collect(),
        }
    }
}

/// The file's text for `names`: a JSON array of strings, sorted, in the
/// shortest form, and a newline. For no name, `[]`.
pub(super) fn print(names: &BTreeSet<Hash>) -> String {
    let items: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
    format!("[{}]\n", items.join(","))
}

/// The names of the JSON array in `text`.
fn parse(text: &str) -> Result<BTreeSet<Hash>, ProdromeError> {
    let entries: Vec<String> = prodrome_json::from_str(text)
        .map_err(|refused| ProdromeError::Store(format!("{FILE}: {refused}")))?;
    entries
        .into_iter()
        .map(|entry| Hash::new(entry).map_err(|error| error.within(&FILE)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(digit: char) -> Hash {
        Hash::new(digit.to_string().repeat(64)).expect("64 hex digits")
    }

    #[test]
    fn the_print_of_no_name_is_an_empty_array() {
        assert_eq!(print(&BTreeSet::new()), "[]\n");
    }

    #[test]
    fn the_print_is_sorted_and_read_back() {
        let names: BTreeSet<Hash> = [name('b'), name('a')].into();
        let text = print(&names);
        assert_eq!(text, format!("[\"{}\",\"{}\"]\n", name('a'), name('b')));
        assert_eq!(parse(&text), Ok(names));
    }

    #[test]
    fn a_text_that_is_not_an_array_of_names_is_refused() {
        for text in ["", "{}", "[1]", "[\"abc\"]", "[\"A\"]"] {
            assert!(parse(text).is_err(), "{text:?}");
        }
    }
}
