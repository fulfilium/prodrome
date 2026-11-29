//! Whether the arguments of a call fit its body: the count, the sort of each
//! argument, and the value that each sort admits
//! (`docs/design-kernel-definitions.md`, section 2, "The sorts"). `expand`
//! decides the fit of a call before it builds any of it.

use prodrome_data::event::TodoId;

use super::{Argument, Given, Scalars, Sort, Unfit};
use crate::fpl::{admit_instant, admit_span};

/// The arguments, where their count is the count of `sorts` and each is of
/// its parameter's sort: a number fits `unit` and `real`, and each other
/// kind of argument fits the sort of its name. The values are not read.
///
/// # Errors
///
/// Returns [`Unfit::Count`], or [`Unfit::Sort`] for the first argument of
/// another sort.
pub(crate) fn sorted<A, S: Scalars>(sorts: &[Sort], args: &[Argument<A, S>]) -> Result<(), Unfit> {
    if sorts.len() != args.len() {
        return Err(Unfit::Count {
            parameters: sorts.len(),
            arguments: args.len(),
        });
    }
    for (index, (sort, arg)) in sorts.iter().zip(args).enumerate() {
        let fits = match (arg, sort) {
            (Argument::Term(_), Sort::Term)
            | (Argument::Number(_), Sort::Unit | Sort::Real)
            | (Argument::At(_), Sort::Instant)
            | (Argument::Span(_), Sort::Span)
            | (Argument::Entity(_), Sort::Entity) => true,
            (
                Argument::Term(_)
                | Argument::Number(_)
                | Argument::At(_)
                | Argument::Span(_)
                | Argument::Entity(_),
                _,
            ) => false,
        };
        if !fits {
            return Err(Unfit::Sort { index, sort: *sort });
        }
    }
    Ok(())
}

/// The arguments, where they are [`sorted`] and each sort admits its
/// argument's value: a unit in `[0, 1]`, a finite real, an instant of the
/// years 1 to 9999, a span of at most 64 bits of microseconds, and a todo
/// id.
///
/// # Errors
///
/// Returns the refusal of [`sorted`], or [`Unfit::Value`] for the first
/// argument whose value its sort refuses.
pub(crate) fn fit<A>(sorts: &[Sort], args: &[Argument<A, Given>]) -> Result<(), Unfit> {
    sorted(sorts, args)?;
    for (index, (sort, arg)) in sorts.iter().zip(args).enumerate() {
        let refused = |why: String| Unfit::Value { index, why };
        match (arg, sort) {
            (Argument::Number(number), Sort::Unit) if !(0.0..=1.0).contains(number) => {
                return Err(refused(format!("a unit must be in [0, 1], got {number}")));
            }
            (Argument::Number(number), Sort::Real) if !number.is_finite() => {
                return Err(refused(format!("a real must be finite, got {number}")));
            }
            (Argument::At(at), _) => {
                admit_instant("an instant", *at).map_err(|e| refused(e.0))?;
            }
            (Argument::Span(span), _) => {
                admit_span("a span", *span).map_err(|e| refused(e.0))?;
            }
            (Argument::Entity(entity), _) => {
                TodoId::new(entity.as_str()).map_err(|e| refused(e.to_string()))?;
            }
            (Argument::Term(_) | Argument::Number(_), _) => {}
        }
    }
    Ok(())
}
