//! The check of law 1 over a directory: every file of `objects/` is a
//! canonical print of SPEC §2 under the SHA-256 of its bytes. It names no
//! type of any schema.

use std::path::Path;

use prodrome_dag::dag::{read_print, Finding, Unread};
use prodrome_dag::spread::spread;
use prodrome_data::literal::{parse_literal, print_literal, Open};

use super::{list, read_object};

/// Checks law 1 over every file of `root/objects/`, and changes nothing.
///
/// Each file must be named `<name>.py` for a well-formed object name, its
/// bytes must hash to the name, its bytes must be UTF-8 text that parses as
/// one literal of SPEC §2 in the open vocabulary ([`Open`]), and the
/// canonical print of that literal must be its bytes. The check reads every
/// file as [`read_print`] reads it, as a store at a schema does, with the
/// open vocabulary in place of the schema's. It takes no file for a husk,
/// because a husk is read only at its schema: a husk is
/// [`Unread::Tampered`] here.
///
/// The findings are [`Finding::Unread`] and [`Finding::Uncanonical`] for
/// each object file that breaks the law, by name, then [`Finding::Garbage`]
/// for each entry that is not named like an object, by path. An empty
/// result means that every file keeps law 1. A root with no `objects/`
/// holds no file.
#[must_use]
pub fn verify_prints(root: &Path) -> Vec<Finding> {
    let dir = root.join("objects");
    let listing = match list(&dir) {
        Ok(listing) => listing,
        Err(error) => return vec![Finding::Io(error)],
    };
    let mut names: Vec<_> = listing.named.iter().map(|(name, _)| name).collect();
    names.sort();
    let mut findings: Vec<Finding> = spread(names, |name| {
        let bytes = match read_object(&dir, name) {
            Ok(bytes) => bytes,
            Err(error) => {
                return Some(Finding::Unread {
                    name: name.clone(),
                    why: Unread::Io(error),
                })
            }
        };
        match read_print(name, &bytes, |text| parse_literal(text, &Open), |_| None) {
            Ok(value) if print_literal(&value).as_bytes() == bytes => None,
            Ok(_) => Some(Finding::Uncanonical(name.clone())),
            Err(why) => Some(Finding::Unread {
                name: name.clone(),
                why,
            }),
        }
    })
    .into_iter()
    .flatten()
    .collect();
    findings.extend(listing.strays("objects").into_iter().map(Finding::Garbage));
    findings
}
