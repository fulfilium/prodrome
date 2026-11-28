//! The findings that make a store not verify.

use std::fmt;

use prodrome::dag::Finding;

/// One or more findings of `prodrome verify`. A value of this type is never
/// empty: [`Findings::of`] gives none for no finding.
#[derive(Debug, Clone, PartialEq)]
pub struct Findings(Vec<Finding>);

impl Findings {
    /// The findings, or `None` where there is no finding.
    pub fn of(findings: Vec<Finding>) -> Option<Findings> {
        (!findings.is_empty()).then_some(Findings(findings))
    }

    pub fn as_slice(&self) -> &[Finding] {
        &self.0
    }
}

impl fmt::Display for Findings {
    /// Each finding in the words of `prodrome verify`, separated by `; `.
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, finding) in self.0.iter().enumerate() {
            if index > 0 {
                out.write_str("; ")?;
            }
            write!(out, "{finding}")?;
        }
        Ok(())
    }
}
