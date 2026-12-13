//! Typst markup source, the type of the words that a todo's body and an
//! entry hold.

use prodrome_data::literal::codec::Literal;
use prodrome_data::newtype_str;

newtype_str! {
    /// Typst markup source: the inside of a `[..]` block. The core stores and
    /// prints it, and never interprets it. It is a different type from a
    /// string source, because `]` is structure in markup and `"` is
    /// structure in a string.
    #[derive(Default, Literal)]
    #[literal(crate = prodrome_data)]
    MarkupSource
}

impl MarkupSource {
    pub fn new(text: impl Into<String>) -> MarkupSource {
        MarkupSource(text.into())
    }
}
