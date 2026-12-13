//! A closed set of words: a type whose values each have one word in a stored
//! literal.

use prodrome_data::literal::ProdromeError;

/// A type that a stored literal holds as one of a fixed set of words.
pub trait Word: Copy + 'static {
    /// Every value, in the order that a program lists them.
    const ALL: &'static [Self];

    /// The word of the value.
    fn as_str(self) -> &'static str;

    /// Reads a value from its word. `field` names the field in the refusal.
    ///
    /// # Errors
    ///
    /// The text is not the word of a value.
    fn parse(field: &str, text: &str) -> Result<Self, ProdromeError> {
        Self::ALL
            .iter()
            .copied()
            .find(|value| value.as_str() == text)
            .ok_or_else(|| {
                let mut known: Vec<&str> = Self::ALL.iter().map(|value| value.as_str()).collect();
                known.sort_unstable();
                ProdromeError::invalid(format!("{field} must be one of {known:?}, got {text:?}"))
            })
    }
}
