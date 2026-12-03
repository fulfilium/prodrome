//! The steps of a write at which the unit tests inject a fault or look at
//! the store: the record of a group, the staging of one print, the sync of
//! the batch, the rename of one print, the sync of the directory, and the
//! record of heads. Outside the unit tests, no step fails here and nothing
//! looks.

use prodrome_data::literal::ProdromeError;

/// A step of [`super::publish::publish`], or of the write around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    /// The durable write of the record of a group, before its members.
    Group,
    /// The staging of the print at this place in the batch.
    Stage(usize),
    /// The sync of every staged byte.
    Sync,
    /// The rename of the print at this place in the batch.
    Rename(usize),
    /// The sync of `objects/` after the renames.
    SyncDir,
    /// The write of the record of heads, after every placement of the hold.
    Heads,
}

/// What [`super::publish::publish`] calls before each step: [`at`] where a
/// unit test may refuse the step, and [`seen`] where it may only look.
pub(super) type Cut = fn(Step) -> Result<(), ProdromeError>;

/// What a unit test runs before each step: it reads the store.
#[cfg(test)]
pub(super) type Look = std::rc::Rc<dyn Fn(Step)>;

#[cfg(test)]
thread_local! {
    static AT: std::cell::Cell<Option<Step>> = const { std::cell::Cell::new(None) };
    static LOOK: std::cell::RefCell<Option<Look>> =
        const { std::cell::RefCell::new(None) };
}

/// The fault injected at `step`, if a unit test injected one there, after
/// the look of a unit test at `step`.
///
/// # Errors
///
/// In a unit test, where the test injected a fault at `step`.
pub(super) fn at(step: Step) -> Result<(), ProdromeError> {
    seen(step)?;
    #[cfg(test)]
    if AT.with(std::cell::Cell::get) == Some(step) {
        return Err(ProdromeError::Store(format!(
            "a fault injected at {step:?}"
        )));
    }
    Ok(())
}

/// The look of a unit test at `step`, which runs before the step does. It
/// never fails the step.
///
/// # Errors
///
/// Never; the type is that of [`Cut`].
#[allow(clippy::unnecessary_wraps)]
pub(super) fn seen(step: Step) -> Result<(), ProdromeError> {
    #[cfg(test)]
    if let Some(look) = LOOK.with(|look| look.borrow().clone()) {
        look(step);
    }
    let _ = step;
    Ok(())
}

/// A fault at `step` for the placements of this thread, or none.
#[cfg(test)]
pub(super) fn inject(step: Option<Step>) {
    AT.with(|at| at.set(step));
}

/// A look at each step of the writes of this thread, or none.
#[cfg(test)]
pub(super) fn look(at: Option<Look>) {
    LOOK.with(|look| *look.borrow_mut() = at);
}
