//! A pull answered in several pieces, cut only between groups (SPEC §3,
//! "A pull in pieces"; law 127).
//!
//! A store of record that answers a pull in pieces sends the objects that
//! [`Lacking::lacking`](super::frontier::Lacking::lacking) lists, in that
//! order, a few at a time. [`cut`] divides that list into pieces. The
//! caller gives each object a group, for example the thread of messages
//! that the object belongs to, and a number of bytes, for example the
//! length of the print that the caller sends. A cut falls only where every
//! group lies wholly on one side of it, so a replica never holds part of a
//! group that the next piece completes. The pieces grow by the
//! [`Schedule`]: the first piece is small, so that a replica can show its
//! first screen soon, and each later piece is larger, up to a ceiling.

#![warn(clippy::pedantic)]

use std::collections::BTreeMap;
use std::num::NonZeroUsize;

/// The sizes in bytes that the pieces of one pull aim for: the first size,
/// and then each size multiplied by the growth, up to the ceiling.
///
/// The growth is a whole number. A growth of 1 gives pieces of one size,
/// and a growth of 2 doubles each size. One shape covers the schedules that
/// a pull needs, so the type is a product and not a sum of schedules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Schedule {
    first: NonZeroUsize,
    growth: NonZeroUsize,
    ceiling: NonZeroUsize,
}

/// A ceiling below the first size, given to [`Schedule::new`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the ceiling {ceiling} of a schedule is below its first size {first}")]
pub struct CeilingBelowFirst {
    /// The first size that was given.
    pub first: NonZeroUsize,
    /// The ceiling that was given.
    pub ceiling: NonZeroUsize,
}

impl Schedule {
    /// The schedule whose first piece aims for `first` bytes, and whose
    /// each later piece aims for `growth` times the size before it, at most
    /// `ceiling` bytes.
    ///
    /// # Errors
    ///
    /// [`CeilingBelowFirst`] when `ceiling` is less than `first`.
    pub fn new(
        first: NonZeroUsize,
        growth: NonZeroUsize,
        ceiling: NonZeroUsize,
    ) -> Result<Self, CeilingBelowFirst> {
        if ceiling < first {
            return Err(CeilingBelowFirst { first, ceiling });
        }
        Ok(Self {
            first,
            growth,
            ceiling,
        })
    }

    /// The size of the first piece.
    #[must_use]
    pub fn first(&self) -> NonZeroUsize {
        self.first
    }

    /// The size of the piece after a piece of `size` bytes: `size` times
    /// the growth, at most the ceiling.
    #[must_use]
    pub fn after(&self, size: NonZeroUsize) -> NonZeroUsize {
        size.saturating_mul(self.growth).min(self.ceiling)
    }
}

/// `objects` cut into pieces, in their order, by `schedule`. `bytes` gives
/// the size of an object, and `group` gives the group of an object.
///
/// The pieces, joined in order, are `objects`, and no piece is empty. A
/// cut falls only between two objects where no group has an object on each
/// side. The objects between two such places form a block: one group, or
/// several groups whose objects come between each other's in the order.
/// Each piece takes whole blocks until it holds at least its size of the
/// schedule, so it holds less than its size without its last block. The
/// last piece takes the blocks that remain. So a block larger than its
/// piece's size is a piece of its own, or ends the piece that it starts
/// in.
///
/// Each prefix of the list of [`Lacking::lacking`], and of the list of
/// [`Lacking::wanted_first`], is closed under parents, joined to what the
/// replica holds. So when `objects` is one of them, a replica that applies
/// the pieces in order holds each object's parents before the object.
///
/// [`Lacking::lacking`]: super::frontier::Lacking::lacking
/// [`Lacking::wanted_first`]: super::frontier::Lacking::wanted_first
pub fn cut<'o, T, K: Ord>(
    objects: &'o [T],
    schedule: &Schedule,
    bytes: impl Fn(&T) -> usize,
    group: impl Fn(&T) -> K,
) -> Vec<&'o [T]> {
    // The place of the last object of each object's group.
    let mut seen: BTreeMap<K, usize> = BTreeMap::new();
    let mut ends = vec![0; objects.len()];
    for (at, object) in objects.iter().enumerate().rev() {
        ends[at] = *seen.entry(group(object)).or_insert(at);
    }
    let mut size = schedule.first;
    let mut pieces = Vec::new();
    let (mut start, mut held, mut block_end) = (0, 0_usize, 0);
    for (at, (object, &end)) in objects.iter().zip(&ends).enumerate() {
        held = held.saturating_add(bytes(object));
        block_end = block_end.max(end);
        if block_end == at && held >= size.get() {
            pieces.push(&objects[start..=at]);
            start = at + 1;
            held = 0;
            size = schedule.after(size);
        }
    }
    if start < objects.len() {
        pieces.push(&objects[start..]);
    }
    pieces
}
