//! A group: objects that a store admits whole or not at all, and that a
//! reading shows whole or not at all (SPEC §3, "A group").

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::Hash;
use prodrome_data::literal::codec::{Literal, Record};
use prodrome_data::literal::{parse_literal, print_literal, ProdromeError, Table};

/// The names of two or more objects that a writer made as one act.
///
/// A store keeps a group as a record file, `groups/<name>.py`, whose bytes
/// are [`Group::print`] and whose name is the hash of those bytes. A
/// reading holds back every member of a group until it holds every member
/// ([`super::Dag::interior`]). A group of one object is no group, because
/// a store places one object with one rename, so [`Group::new`] refuses it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Literal)]
#[literal(crate = prodrome_data, new = Group::new)]
pub struct Group {
    members: BTreeSet<Hash>,
}

impl Group {
    /// The group of `members`.
    ///
    /// # Errors
    ///
    /// `members` holds fewer than two names.
    pub fn new(members: BTreeSet<Hash>) -> Result<Group, ProdromeError> {
        if members.len() < 2 {
            return Err(ProdromeError::invalid(
                "a group names two or more objects: one object is placed whole by one rename",
            ));
        }
        Ok(Group { members })
    }

    /// The names of the objects of the group, in name order.
    #[must_use]
    pub fn members(&self) -> &BTreeSet<Hash> {
        &self.members
    }

    /// The canonical print: `Group(members=(<names>))`, with the names in
    /// name order, and no newline after it. The print holds no line end, so
    /// a conversion of line ends by version control leaves it as it is.
    #[must_use]
    pub fn print(&self) -> String {
        print_literal(&self.to_value())
    }

    /// The name of the record: the hash of its print.
    #[must_use]
    pub fn name(&self) -> Hash {
        Hash::of_bytes(self.print().as_bytes())
    }

    /// Reads `bytes` as the record named `name`. Only a canonical print
    /// whose hash is `name` reads.
    ///
    /// # Errors
    ///
    /// The bytes do not hash to `name`, are not text, do not parse as a
    /// `Group` of two or more names, or are not the canonical print of the
    /// group that they parse to.
    pub fn read(name: &Hash, bytes: &[u8]) -> Result<Group, ProdromeError> {
        if Hash::of_bytes(bytes) != *name {
            return Err(ProdromeError::invalid(format!(
                "the record of a group does not hash to its name {name}"
            )));
        }
        let text = std::str::from_utf8(bytes)
            .map_err(|_| ProdromeError::invalid("the record of a group is not text"))?;
        let group = Group::from_value(&parse_literal(text, &Table(&[Group::CONSTRUCTOR]))?)?;
        if group.print() == text {
            Ok(group)
        } else {
            Err(ProdromeError::invalid(
                "the record of a group is not in its canonical print",
            ))
        }
    }
}

/// The groups that a DAG reads, with each member's groups, so that a step
/// of [`super::Dag::grow`] finds the groups of the objects that it takes in
/// without a pass over every group.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Groups {
    all: BTreeSet<Group>,
    of: BTreeMap<Hash, Vec<Group>>,
}

impl Groups {
    pub(super) fn new(all: BTreeSet<Group>) -> Groups {
        let mut of: BTreeMap<Hash, Vec<Group>> = BTreeMap::new();
        for group in &all {
            for member in group.members() {
                of.entry(member.clone()).or_default().push(group.clone());
            }
        }
        Groups { all, of }
    }

    pub(super) fn all(&self) -> &BTreeSet<Group> {
        &self.all
    }

    /// The groups that name `member`.
    pub(super) fn of(&self, member: &Hash) -> &[Group] {
        self.of.get(member).map_or(&[], Vec::as_slice)
    }
}

/// The units of a walk over objects that wait ([`super::Dag::grow`]),
/// each object by its place among the names. An object that no group
/// names is a unit of its own; the waiting members of groups that share a
/// member are one unit, named by the place of one of them.
pub(super) struct Units {
    /// The unit of each place.
    pub(super) unit: Vec<usize>,
    /// The places of each unit, under the unit's own place.
    pub(super) members: Vec<Vec<usize>>,
    /// Each unit with a member that neither the history nor the names hold.
    pub(super) lacking: BTreeSet<usize>,
}

impl Units {
    /// The units of `names`, which are in name order, under `groups`;
    /// `history` says whether the history holds a name.
    pub(super) fn of(names: &[&Hash], groups: &Groups, history: impl Fn(&Hash) -> bool) -> Units {
        let mut root: Vec<usize> = (0..names.len()).collect();
        let mut lacks = vec![false; names.len()];
        for (at, name) in names.iter().enumerate() {
            for group in groups.of(name) {
                for member in group.members() {
                    match names.binary_search(&member) {
                        Ok(other) => {
                            let (one, two) = (find(&mut root, at), find(&mut root, other));
                            root[one.max(two)] = one.min(two);
                        }
                        Err(_) if !history(member) => lacks[at] = true,
                        Err(_) => {}
                    }
                }
            }
        }
        let unit: Vec<usize> = (0..names.len()).map(|at| find(&mut root, at)).collect();
        let mut members = vec![Vec::new(); names.len()];
        let mut lacking = BTreeSet::new();
        for (at, &of) in unit.iter().enumerate() {
            members[of].push(at);
            if lacks[at] {
                lacking.insert(of);
            }
        }
        Units {
            unit,
            members,
            lacking,
        }
    }
}

/// The root of `at` in the forest `root`, with each place on the way made
/// to point at the root.
fn find(root: &mut [usize], at: usize) -> usize {
    let mut top = at;
    while root[top] != top {
        top = root[top];
    }
    let mut on = at;
    while root[on] != top {
        let next = root[on];
        root[on] = top;
        on = next;
    }
    top
}

#[cfg(test)]
mod tests {
    use super::Group;
    use prodrome_data::event::Hash;

    fn name(byte: &str) -> Hash {
        Hash::of_bytes(byte.as_bytes())
    }

    #[test]
    fn a_record_reads_only_as_its_canonical_print_under_its_name() {
        let group = Group::new([name("a"), name("b")].into()).expect("two names");
        let print = group.print();
        assert!(print.starts_with("Group(members=("));
        assert_eq!(
            Group::read(&group.name(), print.as_bytes()).as_ref(),
            Ok(&group)
        );
        for cut in 0..print.len() {
            let part = &print.as_bytes()[..cut];
            assert!(Group::read(&Hash::of_bytes(part), part).is_err(), "{cut}");
        }
        assert!(Group::read(&name("other"), print.as_bytes()).is_err());
        let spaced = format!("{print} ");
        assert!(Group::read(&Hash::of_bytes(spaced.as_bytes()), spaced.as_bytes()).is_err());
    }

    #[test]
    fn a_group_names_two_or_more_objects() {
        assert!(Group::new([].into()).is_err());
        assert!(Group::new([name("a")].into()).is_err());
        let one = Group::new([name("a"), name("b")].into()).expect("two names");
        let print = one.print().replace(&format!(", '{}'", name("b")), "");
        let print = print.replace(&format!("'{}', ", name("b")), "");
        assert!(Group::read(&Hash::of_bytes(print.as_bytes()), print.as_bytes()).is_err());
    }
}
