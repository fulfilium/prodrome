//! An array of a tape.

use crate::at::At;
use crate::refused::{Problem, Refused};

/// An array of a tape.
#[derive(Clone, Copy, Debug)]
pub struct Arr<'t> {
    /// The array itself.
    at: At<'t>,
    len: u32,
}

/// The items of an array, in order.
#[derive(Clone, Debug)]
pub struct Items<'t> {
    at: At<'t>,
    /// The index of the next item.
    next: u32,
    left: u32,
}

impl<'t> Iterator for Items<'t> {
    type Item = At<'t>;

    fn next(&mut self) -> Option<At<'t>> {
        self.left = self.left.checked_sub(1)?;
        let tape = self.at.tape();
        let item = At::new(tape, self.next);
        self.next = tape.next(self.next);
        Some(item)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left as usize, Some(self.left as usize))
    }
}

impl ExactSizeIterator for Items<'_> {}

impl<'t> Arr<'t> {
    pub(crate) fn new(at: At<'t>, len: u32) -> Arr<'t> {
        Arr { at, len }
    }

    /// The number of items.
    #[must_use]
    pub fn len(self) -> usize {
        self.len as usize
    }

    /// Whether the array has no item.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.len == 0
    }

    /// The items, in order.
    #[must_use]
    pub fn items(self) -> Items<'t> {
        Items {
            at: self.at,
            next: self.at.index() + 1,
            left: self.len,
        }
    }

    /// The items of an array of exactly `N` items.
    ///
    /// # Errors
    ///
    /// An array of another length.
    pub fn exact<const N: usize>(self) -> Result<[At<'t>; N], Refused> {
        if self.len() != N {
            return Err(Refused::new(Problem::Length {
                expected: N,
                found: self.len(),
            }));
        }
        // The length is `N`, so the loop writes every slot.
        let mut items = [self.at; N];
        for (slot, item) in items.iter_mut().zip(self.items()) {
            *slot = item;
        }
        Ok(items)
    }
}
