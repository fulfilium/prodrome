//! An object of a tape, and the reads of its members by name.

use crate::arm::{Arm, Holder};
use crate::at::At;
use crate::claimed::{Claimed, View};
use crate::refused::{Problem, Refused, Step};
use crate::FromJson;

/// An object of a tape.
#[derive(Clone, Copy, Debug)]
pub struct Obj<'t> {
    /// The object itself.
    at: At<'t>,
    len: u32,
}

/// What a read of the members of an object does with a key that the type
/// does not declare.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unknown {
    /// The read passes over the member.
    Pass,
    /// The read refuses the object, as serde does under
    /// `#[serde(deny_unknown_fields)]`.
    Refuse,
}

/// The members of an object, in the order of the text: the key of each, and
/// its value.
#[derive(Clone, Debug)]
pub struct Members<'t> {
    at: At<'t>,
    /// The index of the key of the next member.
    next: u32,
    left: u32,
}

impl<'t> Iterator for Members<'t> {
    type Item = (At<'t>, At<'t>);

    fn next(&mut self) -> Option<Self::Item> {
        self.left = self.left.checked_sub(1)?;
        let tape = self.at.tape();
        let key = At::new(tape, self.next);
        let value = At::new(tape, self.next + 1);
        self.next = tape.next(self.next + 1);
        Some((key, value))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left as usize, Some(self.left as usize))
    }
}

impl<'t> Obj<'t> {
    pub(crate) fn new(at: At<'t>, len: u32) -> Obj<'t> {
        Obj { at, len }
    }

    /// The number of members.
    #[must_use]
    pub fn len(self) -> usize {
        self.len as usize
    }

    /// Whether the object has no member.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.len == 0
    }

    /// The members: the key of each and its value. Each key is a string.
    #[must_use]
    pub fn members(self) -> Members<'t> {
        Members {
            at: self.at,
            next: self.at.index() + 1,
            left: self.len,
        }
    }

    /// Finds the members whose keys are `names`, in one pass over the
    /// members: the value of the member whose key is `names[i]` goes to
    /// `slots[i]`. A slot stays `None` where no key is the name. The pass
    /// skips each member whose key `view` claims. Under [`View::Flattened`]
    /// the pass passes over every key that is none of the names, whatever
    /// `unknown` is.
    ///
    /// # Errors
    ///
    /// A key given twice for one name, and under [`Unknown::Refuse`] and
    /// [`View::Whole`] a key that is none of the names.
    pub fn slots(
        self,
        names: &'static [&'static str],
        slots: &mut [Option<At<'t>>],
        unknown: Unknown,
        view: View<'_>,
    ) -> Result<(), Refused> {
        let (claimed, unknown) = match view {
            View::Whole(claimed) => (claimed, unknown),
            View::Flattened(claimed) => (claimed, Unknown::Pass),
        };
        for (key, value) in self.members() {
            let key = key.str()?;
            if claimed.holds(key) {
                continue;
            }
            match (names.iter().position(|name| *name == key), unknown) {
                (Some(found), Unknown::Pass | Unknown::Refuse) => {
                    if slots[found].is_some() {
                        return Err(Refused::new(Problem::Duplicate(names[found])));
                    }
                    slots[found] = Some(value);
                }
                (None, Unknown::Pass) => {}
                (None, Unknown::Refuse) => {
                    return Err(Refused::new(Problem::Unknown {
                        key: key.to_owned(),
                        expected: names,
                    }))
                }
            }
        }
        Ok(())
    }

    /// The value of the field `name`, which [`Obj::slots`] found in `slot`,
    /// read as `T`.
    ///
    /// # Errors
    ///
    /// A missing field, and the refusal of `T::read` with the field in its
    /// path.
    pub fn get<T: FromJson>(self, slot: Option<At<'t>>, name: &'static str) -> Result<T, Refused> {
        let at = slot.ok_or_else(|| Refused::new(Problem::Missing(name)))?;
        T::read(at).map_err(|refused| refused.within(Step::Field(name)))
    }

    /// The value of the field `name`, which [`Obj::slots`] found in `slot`,
    /// read as `T`, or the value of `absent` where the field is missing.
    ///
    /// # Errors
    ///
    /// The refusal of `T::read` with the field in its path.
    pub fn get_or_else<T: FromJson>(
        self,
        slot: Option<At<'t>>,
        name: &'static str,
        absent: impl FnOnce() -> T,
    ) -> Result<T, Refused> {
        match slot {
            Some(at) => T::read(at).map_err(|refused| refused.within(Step::Field(name))),
            None => Ok(absent()),
        }
    }

    /// The tag of an enum that serde tags inside the object: the string of
    /// the member whose key is `key`. The read skips a member whose key
    /// `claimed` holds.
    ///
    /// # Errors
    ///
    /// A missing member, a member given twice, or a value that is not a
    /// string.
    pub fn tag(self, key: &'static str, claimed: Claimed<'_>) -> Result<&'t str, Refused> {
        let mut found = None;
        for (name, value) in self.members() {
            if name.str()? == key && !claimed.holds(key) {
                if found.is_some() {
                    return Err(Refused::new(Problem::Duplicate(key)));
                }
                found = Some(value);
            }
        }
        found
            .ok_or_else(|| Refused::new(Problem::Missing(key)))?
            .str()
            .map_err(|refused| refused.within(Step::Field(key)))
    }

    /// The refusal of a tag that names no variant, where the tag is the
    /// member `key`.
    #[cold]
    #[must_use]
    pub fn unknown_tag(key: &'static str, arm: &str, expected: &'static [&'static str]) -> Refused {
        Refused::new(Problem::Arm {
            arm: arm.to_owned(),
            expected,
        })
        .within(Step::Field(key))
    }

    /// The variant of an enum that serde tags beside its content: the
    /// string of the member `tag` names the variant, and the member
    /// `content` holds the content. A unit variant may have no content.
    ///
    /// # Errors
    ///
    /// A missing tag, a member given twice, a tag that is not a string, and
    /// what [`Obj::slots`] refuses.
    pub fn arm(
        self,
        names: &'static [&'static str; 2],
        unknown: Unknown,
        view: View<'_>,
    ) -> Result<Arm<'t>, Refused> {
        let [tag, content] = *names;
        let mut slots = [None; 2];
        self.slots(names, &mut slots, unknown, view)?;
        let name = slots[0]
            .ok_or_else(|| Refused::new(Problem::Missing(tag)))?
            .str()
            .map_err(|refused| refused.within(Step::Field(tag)))?;
        Ok(Arm::new(name, slots[1], Holder::Field { tag, content }))
    }
}
