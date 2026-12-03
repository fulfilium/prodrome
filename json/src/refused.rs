//! A refusal: why a text was refused, or why a value of the text does not
//! read as the type that a program asked for, and where in the text.

use std::fmt;

/// A refused text or value: the path to the value, and the problem.
///
/// The path is empty for a refusal of the text. It prints as in
/// `[0].text: expected a string, found a number`.
#[derive(Clone, Debug, PartialEq)]
pub struct Refused(Box<Detail>);

#[derive(Clone, Debug, PartialEq)]
struct Detail {
    /// The steps from the root to the value, innermost first: a read adds
    /// the step of each level as the refusal leaves it.
    path: Vec<Step>,
    problem: Problem,
}

/// One step of a path, from an array or an object to one of its values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// The item at this index of an array.
    Index(usize),
    /// The value of a member whose key is a name that a type declares.
    Field(&'static str),
    /// The value of a member whose key is text of the JSON: a key of a map,
    /// or the name of a variant.
    Key(String),
}

/// What was refused.
#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    /// The text is not one JSON value. `at` is the byte offset where the
    /// reader stopped.
    Syntax { syntax: Syntax, at: usize },
    /// The value has another shape than the type reads.
    Expected { expected: Shape, found: Shape },
    /// The number is an integer outside the range of the type, which the
    /// refusal names.
    Range(&'static str),
    /// The array has another number of items than the type reads.
    Length { expected: usize, found: usize },
    /// The object lacks a member that the type requires.
    Missing(&'static str),
    /// The object holds a member that the type declares twice.
    Duplicate(&'static str),
    /// The object holds a member that the type does not declare, and the type
    /// refuses unknown members.
    Unknown {
        key: String,
        expected: &'static [&'static str],
    },
    /// The value names a variant that the enum does not have.
    Arm {
        arm: String,
        expected: &'static [&'static str],
    },
    /// No variant of the untagged enum, which the refusal names, reads the
    /// value.
    Untagged(&'static str),
    /// A conversion of the type refused the value, with this message.
    Message(String),
}

/// The ways in which a text is not one JSON value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Syntax {
    /// The text ends before the value does.
    End,
    /// No value starts here.
    ExpectedValue,
    /// No key of a member starts here.
    ExpectedKey,
    /// No colon follows the key of a member.
    ExpectedColon,
    /// Neither a comma nor the end of the array or object follows a value.
    ExpectedCommaOrClose,
    /// Text follows the value.
    Trailing,
    /// The number does not follow the grammar of a number.
    Number,
    /// The number is infinite as an `f64`.
    OutOfRange,
    /// A string holds a control character, U+0000 to U+001F.
    ControlCharacter,
    /// A string holds an escape that JSON does not have.
    Escape,
    /// An escape `\u` gives half of a surrogate pair without the other half.
    Surrogate,
    /// The text nests deeper than [`DEPTH`](crate::DEPTH) levels.
    TooDeep,
    /// The bytes are not UTF-8.
    NotUtf8,
    /// The text is 4 GiB or longer.
    TooLong,
}

/// The shape of a JSON value, as a refusal names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Null,
    Boolean,
    Number,
    /// An integer: a number without a fraction or an exponent.
    Integer,
    String,
    /// A string of one character.
    Char,
    Array,
    Object,
    /// A string that names a unit variant, or an object of one member that
    /// names any variant.
    Variant,
}

impl Refused {
    #[cold]
    #[must_use]
    pub fn new(problem: Problem) -> Refused {
        Refused(Box::new(Detail {
            path: Vec::new(),
            problem,
        }))
    }

    #[cold]
    pub(crate) fn syntax(syntax: Syntax, at: usize) -> Refused {
        Refused::new(Problem::Syntax { syntax, at })
    }

    /// The refusal of a conversion, with the message that the conversion's
    /// error prints.
    #[cold]
    #[must_use]
    pub fn message(message: &dyn fmt::Display) -> Refused {
        Refused::new(Problem::Message(message.to_string()))
    }

    /// This refusal, of a value one `step` below the value that it was.
    #[cold]
    #[must_use]
    pub fn within(mut self, step: Step) -> Refused {
        self.0.path.push(step);
        self
    }

    /// The problem.
    #[must_use]
    pub fn problem(&self) -> &Problem {
        &self.0.problem
    }

    /// The steps from the root to the refused value, outermost first.
    pub fn path(&self) -> impl Iterator<Item = &Step> {
        self.0.path.iter().rev()
    }
}

impl std::error::Error for Refused {}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        for step in self.path() {
            match step {
                Step::Index(index) => write!(f, "[{index}]")?,
                Step::Field(name) if first => f.write_str(name)?,
                Step::Key(key) if first => f.write_str(key)?,
                Step::Field(name) => write!(f, ".{name}")?,
                Step::Key(key) => write!(f, ".{key}")?,
            }
            first = false;
        }
        if !first {
            f.write_str(": ")?;
        }
        fmt::Display::fmt(&self.0.problem, f)
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::Syntax { syntax, at } => write!(f, "{syntax} at byte {at}"),
            Problem::Expected { expected, found } => {
                write!(f, "expected {expected}, found {found}")
            }
            Problem::Range(ty) => write!(f, "expected an integer in the range of {ty}"),
            Problem::Length { expected, found } => {
                write!(f, "expected an array of {expected} items, found {found}")
            }
            Problem::Missing(name) => write!(f, "missing field `{name}`"),
            Problem::Duplicate(name) => write!(f, "duplicate field `{name}`"),
            Problem::Unknown { key, expected } => {
                write!(f, "unknown field `{key}`, expected ")?;
                one_of(f, expected)
            }
            Problem::Arm { arm, expected } => {
                write!(f, "unknown variant `{arm}`, expected ")?;
                one_of(f, expected)
            }
            Problem::Untagged(name) => {
                write!(f, "data did not match any variant of untagged enum {name}")
            }
            Problem::Message(message) => f.write_str(message),
        }
    }
}

/// Prints the names that a refusal expected.
fn one_of(f: &mut fmt::Formatter<'_>, names: &[&str]) -> fmt::Result {
    match names {
        [] => f.write_str("nothing"),
        [name] => write!(f, "`{name}`"),
        [names @ .., last] => {
            f.write_str("one of ")?;
            for name in names {
                write!(f, "`{name}`, ")?;
            }
            write!(f, "`{last}`")
        }
    }
}

impl fmt::Display for Syntax {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Syntax::End => "the text ends early",
            Syntax::ExpectedValue => "expected a value",
            Syntax::ExpectedKey => "expected the key of a member",
            Syntax::ExpectedColon => "expected `:`",
            Syntax::ExpectedCommaOrClose => "expected `,` or the end of the array or object",
            Syntax::Trailing => "text follows the value",
            Syntax::Number => "invalid number",
            Syntax::OutOfRange => "number out of range",
            Syntax::ControlCharacter => "control character in a string",
            Syntax::Escape => "invalid escape",
            Syntax::Surrogate => "half of a surrogate pair",
            Syntax::TooDeep => "the text nests too deep",
            Syntax::NotUtf8 => "the bytes are not UTF-8",
            Syntax::TooLong => "the text is 4 GiB or longer",
        })
    }
}

impl fmt::Display for Shape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Shape::Null => "null",
            Shape::Boolean => "a boolean",
            Shape::Number => "a number",
            Shape::Integer => "an integer",
            Shape::String => "a string",
            Shape::Char => "a string of one character",
            Shape::Array => "an array",
            Shape::Object => "an object",
            Shape::Variant => "a variant",
        })
    }
}
