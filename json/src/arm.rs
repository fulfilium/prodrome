//! The variant of an enum that serde tags outside its content, or beside
//! it: its name, and its content.

use crate::at::At;
use crate::refused::{Problem, Refused, Shape, Step};

/// A variant of an enum, as a text names it: the name, and the value that
/// holds the content of the variant, where there is one.
#[derive(Clone, Copy, Debug)]
pub struct Arm<'t> {
    name: &'t str,
    content: Option<At<'t>>,
    holder: Holder,
}

/// Where the name and the content of a variant are.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Holder {
    /// The name is a string, or the key of the one member of an object whose
    /// value is the content. serde writes this by default.
    Key,
    /// The name is the string of the member `tag`, and the member `content`
    /// holds the content: `#[serde(tag = "...", content = "...")]`.
    Field {
        tag: &'static str,
        content: &'static str,
    },
}

impl<'t> Arm<'t> {
    pub(crate) fn new(name: &'t str, content: Option<At<'t>>, holder: Holder) -> Arm<'t> {
        Arm {
            name,
            content,
            holder,
        }
    }

    /// The name of the variant.
    #[must_use]
    pub fn name(self) -> &'t str {
        self.name
    }

    /// The step from the value of the enum to the content.
    #[cold]
    fn step(self) -> Step {
        match self.holder {
            Holder::Key => Step::Key(self.name.to_owned()),
            Holder::Field { content, .. } => Step::Field(content),
        }
    }

    /// Nothing, for a unit variant: no content, or `null`.
    ///
    /// # Errors
    ///
    /// Content that is not `null`.
    pub fn unit(self) -> Result<(), Refused> {
        match self.content {
            None => Ok(()),
            Some(at) => at.null().map_err(|refused| refused.within(self.step())),
        }
    }

    /// The content, read by `read`, with the content in the path of a
    /// refusal.
    ///
    /// # Errors
    ///
    /// A variant without content, and the refusal of `read`.
    pub fn read_with<T>(self, read: fn(At<'t>) -> Result<T, Refused>) -> Result<T, Refused> {
        match (self.content, self.holder) {
            (Some(at), Holder::Key | Holder::Field { .. }) => {
                read(at).map_err(|refused| refused.within(self.step()))
            }
            (None, Holder::Key) => Err(Refused::new(Problem::Expected {
                expected: Shape::Object,
                found: Shape::String,
            })),
            (None, Holder::Field { content, .. }) => Err(Refused::new(Problem::Missing(content))),
        }
    }

    /// The refusal of a name that is none of `expected`.
    #[cold]
    #[must_use]
    pub fn unknown(self, expected: &'static [&'static str]) -> Refused {
        let refused = Refused::new(Problem::Arm {
            arm: self.name.to_owned(),
            expected,
        });
        match self.holder {
            Holder::Key => refused,
            Holder::Field { tag, .. } => refused.within(Step::Field(tag)),
        }
    }
}
