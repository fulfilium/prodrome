//! A word: the key of a `Defined`, the name that a definition gives a body
//! (SPEC §4, "The schema of definitions").

use prodrome_data::event::{Hash, Name};
use prodrome_data::literal::codec::Literal;
use prodrome_data::literal::{ProdromeError, Value};

prodrome_data::newtype_str!(
    /// A name of a body: an identifier (`^[A-Za-z][A-Za-z0-9_]*$`, the
    /// rule of [`Name`]) that is not 64 lowercase hex characters. A reader
    /// reads such a text in `Call(definition=…)` and in the command line's
    /// `--call` as the hash of a body, so a word never has that form, and a
    /// reader never prints a word that a person could take for a hash.
    Word
);

impl Word {
    /// `text` as a word. `field` names the field in the refusal.
    ///
    /// # Errors
    ///
    /// A text that is no identifier, or that reads as a hash.
    pub fn new(field: &str, text: impl Into<String>) -> Result<Word, ProdromeError> {
        let text = text.into();
        Name::new(field, text.as_str())?;
        if Hash::new(text.as_str()).is_ok() {
            return Err(ProdromeError::invalid(format!(
                "{field} must not read as a hash, 64 lowercase hex characters, got {text:?}"
            )));
        }
        Ok(Word(text))
    }
}

/// The literal of a word is its text. A parse refuses a text that is no
/// word as a `name`.
impl Literal for Word {
    fn to_value(&self) -> Value {
        Value::str(self.as_str())
    }

    fn from_value(value: &Value) -> Result<Self, ProdromeError> {
        Word::new("name", String::from_value(value)?)
    }
}
