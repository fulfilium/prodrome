pub(crate) mod body;
mod closed;
mod depth;
mod expand;
mod expanded;
mod fields_map;
mod fit;
mod fix;
pub mod functor;
mod gas;
pub mod hash;
#[cfg(test)]
mod holed;
mod normalize;
mod scalars;
pub mod schema;
mod stage;

pub use body::{mk_body, Body, BodyF, Draft, Inadmissible};
pub use closed::Closed;
pub use depth::DEPTH;
#[doc(hidden)]
pub use expand::expand_counted;
pub use expand::{expand, mk_call, Bodies, LIMIT};
pub use expanded::{Expanded, ExpandedF, Said, Unexpanded, Unfit};
pub use functor::{Argument, CurvePoint, KernelF, Member, Term, TermF};
pub use gas::gas;
pub use hash::Hashed;
pub use scalars::{At, Given, Hole, Holed, Number, Param, Scalars, Sort, Span};
#[doc(hidden)]
pub use stage::Stage;
