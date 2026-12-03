//! The tape: one pass over a JSON text checks the text and writes one node
//! of 16 bytes for each value, in the order in which the values start.
//!
//! An array or an object holds the number of its items and the index of the
//! node after its last item, so that a reader steps over it in one step. A
//! string holds the span of its bytes in the text. A string with an escape
//! holds the span of its unescaped bytes in one buffer of the tape, which the
//! pass writes once. A number holds its value. The pass allocates no memory
//! for a single value: it grows the vector of nodes and the buffer, and it
//! keeps the arrays and the objects that are open on a stack of fixed size.
//!
//! The pass accepts exactly the texts that `serde_json::from_str` reads as a
//! `serde_json::Value` (law 127): the grammar of RFC 8259, with at most
//! [`DEPTH`] levels of nesting, and with each number finite as an `f64`.

use crate::at::At;
use crate::refused::{Refused, Syntax};

/// The most levels of arrays and objects that a text can nest. `serde_json`
/// refuses a text that nests deeper. A reader reads one level by one call,
/// so the bound also bounds the stack of a read.
pub const DEPTH: usize = 127;

/// One value of a text.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Node {
    Null,
    True,
    False,
    /// An integer from 0 to `u64::MAX`.
    Unsigned(u64),
    /// An integer from `i64::MIN` to -1.
    Negative(i64),
    /// Any other number: a number with a fraction or an exponent, `-0`, or
    /// an integer outside the range of `u64` and `i64`. It is finite.
    Float(f64),
    /// A string without an escape: the span of its bytes in the text,
    /// without the quotes.
    Text {
        start: u32,
        end: u32,
    },
    /// A string with an escape: the span of its unescaped bytes in the
    /// buffer of the tape.
    Unescaped {
        start: u32,
        end: u32,
    },
    /// An array: the number of its items, and the index of the node after
    /// its last item.
    Array {
        len: u32,
        next: u32,
    },
    /// An object: the number of its members, and the index of the node after
    /// its last member. Each member is a node of its key, which is a string,
    /// and the nodes of its value.
    Object {
        len: u32,
        next: u32,
    },
}

const _: () = assert!(std::mem::size_of::<Node>() == 16);

/// A JSON text, checked once, as a sequence of nodes.
#[derive(Debug)]
pub struct Tape<'t> {
    text: &'t str,
    nodes: Vec<Node>,
    unescaped: String,
}

impl<'t> Tape<'t> {
    /// The tape of `text`.
    ///
    /// # Errors
    ///
    /// A text that is not one JSON value, a value that nests deeper than
    /// [`DEPTH`] levels, a number that is infinite as an `f64`, or a text of
    /// 4 GiB or more. The refusal names the reason and the byte offset of
    /// the refusal.
    pub fn new(text: &'t str) -> Result<Tape<'t>, Refused> {
        if u32::try_from(text.len()).is_err() {
            return Err(Refused::syntax(Syntax::TooLong, 0));
        }
        let mut pass = Pass {
            text,
            bytes: text.as_bytes(),
            pos: 0,
            // A value of a text takes 6 bytes or more on average in most
            // texts, so this capacity grows the vector rarely.
            nodes: Vec::with_capacity(text.len() / 6 + 1),
            unescaped: String::new(),
        };
        pass.run()?;
        Ok(Tape {
            text,
            nodes: pass.nodes,
            unescaped: pass.unescaped,
        })
    }

    /// The tape of `bytes`, after a check that the bytes are UTF-8.
    ///
    /// # Errors
    ///
    /// Bytes that are not UTF-8, with the offset of the first byte that is
    /// not, and the refusals of [`Tape::new`].
    pub fn from_bytes(bytes: &'t [u8]) -> Result<Tape<'t>, Refused> {
        let text = std::str::from_utf8(bytes)
            .map_err(|error| Refused::syntax(Syntax::NotUtf8, error.valid_up_to()))?;
        Tape::new(text)
    }

    /// The value of the whole text, where a read starts.
    #[must_use]
    pub fn root(&self) -> At<'_> {
        At::new(self, 0)
    }

    /// The node at `index`.
    pub(crate) fn node(&self, index: u32) -> Node {
        self.nodes[index as usize]
    }

    /// The index of the node after the value at `index`.
    pub(crate) fn next(&self, index: u32) -> u32 {
        match self.node(index) {
            Node::Array { next, .. } | Node::Object { next, .. } => next,
            Node::Null
            | Node::True
            | Node::False
            | Node::Unsigned(_)
            | Node::Negative(_)
            | Node::Float(_)
            | Node::Text { .. }
            | Node::Unescaped { .. } => index + 1,
        }
    }

    /// The text of a span in the text.
    pub(crate) fn text(&self, start: u32, end: u32) -> &'t str {
        &self.text[start as usize..end as usize]
    }

    /// The text of a span in the buffer of unescaped strings.
    pub(crate) fn unescaped(&self, start: u32, end: u32) -> &str {
        &self.unescaped[start as usize..end as usize]
    }
}

/// An array or an object that the pass has opened and not closed.
#[derive(Clone, Copy)]
struct Open {
    /// The index of its node.
    index: u32,
    /// The number of items so far.
    len: u32,
    container: Container,
}

#[derive(Clone, Copy)]
enum Container {
    Array,
    Object,
}

impl Container {
    fn close(self) -> u8 {
        match self {
            Container::Array => b']',
            Container::Object => b'}',
        }
    }

    fn node(self, len: u32, next: u32) -> Node {
        match self {
            Container::Array => Node::Array { len, next },
            Container::Object => Node::Object { len, next },
        }
    }
}

/// The form of a number, as the pass scans it.
enum Form {
    /// Digits only, after an optional `-`.
    Integer,
    /// A fraction, an exponent, or both.
    Real,
}

/// The state of the pass over a text.
struct Pass<'t> {
    text: &'t str,
    bytes: &'t [u8],
    pos: usize,
    nodes: Vec<Node>,
    unescaped: String,
}

/// A position or a length in a text, as a `u32`. [`Tape::new`] refuses a
/// text of 4 GiB or more, so each position fits. The nodes of a text are
/// fewer than its bytes, and the unescaped bytes of a string are fewer than
/// its escaped bytes, so each index of a node and each position in the
/// buffer fits too.
#[allow(clippy::cast_possible_truncation)]
fn small(n: usize) -> u32 {
    n as u32
}

impl Pass<'_> {
    /// Checks the whole text and writes its nodes.
    fn run(&mut self) -> Result<(), Refused> {
        let mut stack = [Open {
            index: 0,
            len: 0,
            container: Container::Array,
        }; DEPTH];
        let mut depth = 0;
        loop {
            // A value starts here.
            self.space();
            let first = self.peek()?;
            match first {
                b'[' | b'{' => {
                    let container = if first == b'[' {
                        Container::Array
                    } else {
                        Container::Object
                    };
                    if depth == DEPTH {
                        return Err(self.refuse(Syntax::TooDeep));
                    }
                    let index = small(self.nodes.len());
                    self.nodes.push(container.node(0, 0));
                    self.pos += 1;
                    self.space();
                    if self.bytes.get(self.pos) == Some(&container.close()) {
                        self.pos += 1;
                        self.close(index, 0, container);
                    } else {
                        stack[depth] = Open {
                            index,
                            len: 0,
                            container,
                        };
                        depth += 1;
                        if let Container::Object = container {
                            self.key()?;
                        }
                        continue;
                    }
                }
                b'"' => {
                    let node = self.string()?;
                    self.nodes.push(node);
                }
                b't' => self.word(b"true", Node::True)?,
                b'f' => self.word(b"false", Node::False)?,
                b'n' => self.word(b"null", Node::Null)?,
                b'-' | b'0'..=b'9' => self.number()?,
                _ => return Err(self.refuse(Syntax::ExpectedValue)),
            }
            // A value ends here. Close each array and object that ends after
            // it, and stop at the next value.
            loop {
                let Some(top) = depth.checked_sub(1).map(|top| &mut stack[top]) else {
                    self.space();
                    return if self.pos == self.bytes.len() {
                        Ok(())
                    } else {
                        Err(self.refuse(Syntax::Trailing))
                    };
                };
                top.len += 1;
                self.space();
                match self.bytes.get(self.pos) {
                    Some(b',') => {
                        self.pos += 1;
                        if let Container::Object = top.container {
                            self.space();
                            self.key()?;
                        }
                        break;
                    }
                    Some(&byte) if byte == top.container.close() => {
                        self.pos += 1;
                        let Open {
                            index,
                            len,
                            container,
                        } = *top;
                        self.close(index, len, container);
                        depth -= 1;
                    }
                    Some(_) => return Err(self.refuse(Syntax::ExpectedCommaOrClose)),
                    None => return Err(self.refuse(Syntax::End)),
                }
            }
        }
    }

    /// Writes the node of a closed array or object.
    fn close(&mut self, index: u32, len: u32, container: Container) {
        let next = small(self.nodes.len());
        self.nodes[index as usize] = container.node(len, next);
    }

    /// Passes over the whitespace of JSON.
    fn space(&mut self) {
        while let Some(b' ' | b'\n' | b'\r' | b'\t') = self.bytes.get(self.pos) {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Result<u8, Refused> {
        self.bytes
            .get(self.pos)
            .copied()
            .ok_or_else(|| self.refuse(Syntax::End))
    }

    fn refuse(&self, syntax: Syntax) -> Refused {
        Refused::syntax(syntax, self.pos)
    }

    /// Reads the key of a member, and the colon after it.
    fn key(&mut self) -> Result<(), Refused> {
        if self.peek()? != b'"' {
            return Err(self.refuse(Syntax::ExpectedKey));
        }
        let node = self.string()?;
        self.nodes.push(node);
        self.space();
        if self.peek()? != b':' {
            return Err(self.refuse(Syntax::ExpectedColon));
        }
        self.pos += 1;
        Ok(())
    }

    /// Reads `true`, `false` or `null`.
    fn word(&mut self, word: &[u8], node: Node) -> Result<(), Refused> {
        if self.bytes.get(self.pos..self.pos + word.len()) != Some(word) {
            return Err(self.refuse(Syntax::ExpectedValue));
        }
        self.pos += word.len();
        self.nodes.push(node);
        Ok(())
    }

    /// Reads a string from its opening quote.
    fn string(&mut self) -> Result<Node, Refused> {
        self.pos += 1;
        let start = self.pos;
        loop {
            match self.bytes.get(self.pos) {
                Some(b'"') => {
                    let node = Node::Text {
                        start: small(start),
                        end: small(self.pos),
                    };
                    self.pos += 1;
                    return Ok(node);
                }
                Some(b'\\') => return self.escaped(start),
                Some(0..0x20) => return Err(self.refuse(Syntax::ControlCharacter)),
                Some(_) => self.pos += 1,
                None => return Err(self.refuse(Syntax::End)),
            }
        }
    }

    /// Reads the rest of a string that starts at `start` and has an escape
    /// at the position of the pass, and writes it unescaped to the buffer.
    fn escaped(&mut self, start: usize) -> Result<Node, Refused> {
        let from = self.unescaped.len();
        // The start of the bytes that the pass has not yet copied. It and the
        // position of the pass are each at an ASCII byte, so each is at the
        // boundary of a character.
        let mut run = start;
        loop {
            match self.bytes.get(self.pos) {
                Some(b'"') => {
                    self.unescaped.push_str(&self.text[run..self.pos]);
                    self.pos += 1;
                    return Ok(Node::Unescaped {
                        start: small(from),
                        end: small(self.unescaped.len()),
                    });
                }
                Some(b'\\') => {
                    self.unescaped.push_str(&self.text[run..self.pos]);
                    self.pos += 1;
                    let unescaped = self.escape()?;
                    self.unescaped.push(unescaped);
                    run = self.pos;
                }
                Some(0..0x20) => return Err(self.refuse(Syntax::ControlCharacter)),
                Some(_) => self.pos += 1,
                None => return Err(self.refuse(Syntax::End)),
            }
        }
    }

    /// Reads one escape after its backslash.
    fn escape(&mut self) -> Result<char, Refused> {
        let byte = self.peek()?;
        self.pos += 1;
        Ok(match byte {
            b'"' => '"',
            b'\\' => '\\',
            b'/' => '/',
            b'b' => '\u{8}',
            b'f' => '\u{c}',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'u' => return self.unicode(),
            _ => return Err(self.refuse(Syntax::Escape)),
        })
    }

    /// Reads the four hex digits of an escape `\u`, and a second escape
    /// `\u` where the first is the high half of a surrogate pair.
    fn unicode(&mut self) -> Result<char, Refused> {
        let first = self.hex()?;
        let code = match first {
            0xD800..=0xDBFF => {
                if self.bytes.get(self.pos..self.pos + 2) != Some(b"\\u") {
                    return Err(self.refuse(Syntax::Surrogate));
                }
                self.pos += 2;
                let second = self.hex()?;
                if !(0xDC00..=0xDFFF).contains(&second) {
                    return Err(self.refuse(Syntax::Surrogate));
                }
                0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
            }
            0xDC00..=0xDFFF => return Err(self.refuse(Syntax::Surrogate)),
            _ => first,
        };
        char::from_u32(code).ok_or_else(|| self.refuse(Syntax::Surrogate))
    }

    /// Reads four hex digits.
    fn hex(&mut self) -> Result<u32, Refused> {
        let mut code = 0;
        for _ in 0..4 {
            let digit = match self.peek()? {
                byte @ b'0'..=b'9' => byte - b'0',
                byte @ b'a'..=b'f' => byte - b'a' + 10,
                byte @ b'A'..=b'F' => byte - b'A' + 10,
                _ => return Err(self.refuse(Syntax::Escape)),
            };
            code = code * 16 + u32::from(digit);
            self.pos += 1;
        }
        Ok(code)
    }

    /// Passes over a run of digits.
    fn digits(&mut self) {
        while let Some(b'0'..=b'9') = self.bytes.get(self.pos) {
            self.pos += 1;
        }
    }

    /// Passes over a run of one digit or more.
    fn some_digits(&mut self) -> Result<(), Refused> {
        match self.peek()? {
            b'0'..=b'9' => {
                self.digits();
                Ok(())
            }
            _ => Err(self.refuse(Syntax::Number)),
        }
    }

    /// Reads a number. An integer reads as `Unsigned` or `Negative` where
    /// it fits; `-0`, a number with a fraction or an exponent, and any
    /// other integer read as `Float`, by the reader of the standard
    /// library, which rounds correctly.
    fn number(&mut self) -> Result<(), Refused> {
        let start = self.pos;
        if self.bytes.get(self.pos) == Some(&b'-') {
            self.pos += 1;
        }
        match self.peek()? {
            b'0' => self.pos += 1,
            b'1'..=b'9' => self.digits(),
            _ => return Err(self.refuse(Syntax::Number)),
        }
        let mut form = Form::Integer;
        if self.bytes.get(self.pos) == Some(&b'.') {
            self.pos += 1;
            self.some_digits()?;
            form = Form::Real;
        }
        if let Some(b'e' | b'E') = self.bytes.get(self.pos) {
            self.pos += 1;
            if let Some(b'+' | b'-') = self.bytes.get(self.pos) {
                self.pos += 1;
            }
            self.some_digits()?;
            form = Form::Real;
        }
        let text = &self.text[start..self.pos];
        let integer = match form {
            Form::Integer if text.starts_with('-') => text
                .parse::<i64>()
                .ok()
                .filter(|n| *n != 0)
                .map(Node::Negative),
            Form::Integer => text.parse::<u64>().ok().map(Node::Unsigned),
            Form::Real => None,
        };
        let node = match integer {
            Some(node) => node,
            None => match text.parse::<f64>() {
                Ok(float) if float.is_finite() => Node::Float(float),
                Ok(_) | Err(_) => return Err(Refused::syntax(Syntax::OutOfRange, start)),
            },
        };
        self.nodes.push(node);
        Ok(())
    }
}
