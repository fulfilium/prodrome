//! The depth of a term (SPEC §7, "Depth"), and the bound on it.
//!
//! Every reader of a term recurses once for each layer, so the depth of a
//! term decides the stack that a reader needs. A program built for
//! `wasm32-unknown-unknown` has a stack of one MiB. The bound keeps every
//! term that the smart constructors, the parse, `expand` and the link give
//! within what each reader can read on that stack, with a margin that
//! `core/examples/term_depth.rs` measures.
//!
//! The depth of a layer with no child is 0. The depth of any other layer is
//! the depth of its deepest child, plus 1, except for a `Piecewise`, which
//! adds nothing. So the normal form never makes a term deeper: it moves
//! layers beneath a `Piecewise` and splices nested schedules.

use super::KernelF;

/// The greatest depth of a term that the smart constructors build, and of a
/// closed term that the link gives (SPEC §7, "Depth"). It is the depth that
/// the parse admits (a literal nests at most 128 levels, and each level of
/// depth is a level of the literal), and 64 levels more for the layers that
/// a schema writes above a stored term and for the link of a short chain.
pub const DEPTH: usize = 192;

/// The depth of a layer whose deepest child has the depth `deepest`, `None`
/// where it has no child: 0 for no child, and otherwise `deepest + own`.
pub(crate) fn above(own: usize, deepest: Option<usize>) -> usize {
    deepest.map_or(0, |deepest| deepest.saturating_add(own))
}

/// The depth of a layer of the kernel whose children have the depths that
/// `depth` reads.
pub(crate) fn of_kernel<A>(layer: &KernelF<A>, depth: impl Fn(&A) -> usize) -> usize {
    let own = match layer {
        KernelF::Piecewise(_) => 0,
        KernelF::Flat { .. }
        | KernelF::Decay { .. }
        | KernelF::Curve { .. }
        | KernelF::Conj { .. }
        | KernelF::Least { .. }
        | KernelF::Offset { .. }
        | KernelF::Gate { .. }
        | KernelF::Shift { .. }
        | KernelF::Within { .. }
        | KernelF::Importance { .. }
        | KernelF::After { .. }
        | KernelF::Recur { .. }
        | KernelF::Periodic { .. }
        | KernelF::OffsetBy { .. }
        | KernelF::Absent => 1,
    };
    let mut deepest = None;
    layer.each_child(|child| deepest = deepest.max(Some(depth(child))));
    above(own, deepest)
}
