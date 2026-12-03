//! A value of a tape, and the reads of its shapes.

use crate::arm::{Arm, Holder};
use crate::array::Arr;
use crate::object::Obj;
use crate::refused::{Problem, Refused, Shape, Step};
use crate::tape::{Node, Tape};
use crate::FromJson;

/// One value of a [`Tape`]: the place where a read starts.
#[derive(Clone, Copy, Debug)]
pub struct At<'t> {
    tape: &'t Tape<'t>,
    index: u32,
}

/// A number of a text, as the tape holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Number {
    /// An integer from 0 to `u64::MAX`.
    Unsigned(u64),
    /// An integer from `i64::MIN` to -1.
    Negative(i64),
    /// Any other number. It is finite.
    Float(f64),
}

impl<'t> At<'t> {
    pub(crate) fn new(tape: &'t Tape<'t>, index: u32) -> At<'t> {
        At { tape, index }
    }

    pub(crate) fn tape(self) -> &'t Tape<'t> {
        self.tape
    }

    pub(crate) fn index(self) -> u32 {
        self.index
    }

    fn node(self) -> Node {
        self.tape.node(self.index)
    }

    /// The value read as `T`.
    ///
    /// # Errors
    ///
    /// The refusal of `T::read`.
    pub fn read<T: FromJson>(self) -> Result<T, Refused> {
        T::read(self)
    }

    /// The value read as `T`, where the value is the item at `index` of an
    /// array: a refusal names the index in its path.
    ///
    /// # Errors
    ///
    /// The refusal of `T::read`.
    pub fn item<T: FromJson>(self, index: usize) -> Result<T, Refused> {
        T::read(self).map_err(|refused| refused.within(Step::Index(index)))
    }

    /// The shape of the value.
    #[must_use]
    pub fn shape(self) -> Shape {
        match self.node() {
            Node::Null => Shape::Null,
            Node::True | Node::False => Shape::Boolean,
            Node::Unsigned(_) | Node::Negative(_) => Shape::Integer,
            Node::Float(_) => Shape::Number,
            Node::Text { .. } | Node::Unescaped { .. } => Shape::String,
            Node::Array { .. } => Shape::Array,
            Node::Object { .. } => Shape::Object,
        }
    }

    /// The refusal of this value, where a read expected another shape.
    #[cold]
    #[must_use]
    pub fn expected(self, expected: Shape) -> Refused {
        Refused::new(Problem::Expected {
            expected,
            found: self.shape(),
        })
    }

    /// Nothing, where the value is `null`.
    ///
    /// # Errors
    ///
    /// Any other value.
    pub fn null(self) -> Result<(), Refused> {
        match self.node() {
            Node::Null => Ok(()),
            Node::True
            | Node::False
            | Node::Unsigned(_)
            | Node::Negative(_)
            | Node::Float(_)
            | Node::Text { .. }
            | Node::Unescaped { .. }
            | Node::Array { .. }
            | Node::Object { .. } => Err(self.expected(Shape::Null)),
        }
    }

    /// The value, where it is not `null`.
    #[must_use]
    pub fn present(self) -> Option<At<'t>> {
        match self.node() {
            Node::Null => None,
            Node::True
            | Node::False
            | Node::Unsigned(_)
            | Node::Negative(_)
            | Node::Float(_)
            | Node::Text { .. }
            | Node::Unescaped { .. }
            | Node::Array { .. }
            | Node::Object { .. } => Some(self),
        }
    }

    /// The boolean.
    ///
    /// # Errors
    ///
    /// A value that is not `true` or `false`.
    pub fn boolean(self) -> Result<bool, Refused> {
        match self.node() {
            Node::True => Ok(true),
            Node::False => Ok(false),
            Node::Null
            | Node::Unsigned(_)
            | Node::Negative(_)
            | Node::Float(_)
            | Node::Text { .. }
            | Node::Unescaped { .. }
            | Node::Array { .. }
            | Node::Object { .. } => Err(self.expected(Shape::Boolean)),
        }
    }

    /// The number.
    ///
    /// # Errors
    ///
    /// A value that is not a number.
    pub fn number(self) -> Result<Number, Refused> {
        match self.node() {
            Node::Unsigned(n) => Ok(Number::Unsigned(n)),
            Node::Negative(n) => Ok(Number::Negative(n)),
            Node::Float(x) => Ok(Number::Float(x)),
            Node::Null
            | Node::True
            | Node::False
            | Node::Text { .. }
            | Node::Unescaped { .. }
            | Node::Array { .. }
            | Node::Object { .. } => Err(self.expected(Shape::Number)),
        }
    }

    /// The string, unescaped. The text holds a string without an escape,
    /// and the tape holds a string with one, so a read copies neither.
    ///
    /// # Errors
    ///
    /// A value that is not a string.
    pub fn str(self) -> Result<&'t str, Refused> {
        match self.node() {
            Node::Text { start, end } => Ok(self.tape.text(start, end)),
            Node::Unescaped { start, end } => Ok(self.tape.unescaped(start, end)),
            Node::Null
            | Node::True
            | Node::False
            | Node::Unsigned(_)
            | Node::Negative(_)
            | Node::Float(_)
            | Node::Array { .. }
            | Node::Object { .. } => Err(self.expected(Shape::String)),
        }
    }

    /// The array.
    ///
    /// # Errors
    ///
    /// A value that is not an array.
    pub fn array(self) -> Result<Arr<'t>, Refused> {
        match self.node() {
            Node::Array { len, .. } => Ok(Arr::new(self, len)),
            Node::Null
            | Node::True
            | Node::False
            | Node::Unsigned(_)
            | Node::Negative(_)
            | Node::Float(_)
            | Node::Text { .. }
            | Node::Unescaped { .. }
            | Node::Object { .. } => Err(self.expected(Shape::Array)),
        }
    }

    /// The object.
    ///
    /// # Errors
    ///
    /// A value that is not an object.
    pub fn object(self) -> Result<Obj<'t>, Refused> {
        match self.node() {
            Node::Object { len, .. } => Ok(Obj::new(self, len)),
            Node::Null
            | Node::True
            | Node::False
            | Node::Unsigned(_)
            | Node::Negative(_)
            | Node::Float(_)
            | Node::Text { .. }
            | Node::Unescaped { .. }
            | Node::Array { .. } => Err(self.expected(Shape::Object)),
        }
    }

    /// The variant of an enum that serde tags outside its content: a string
    /// that names a unit variant, or an object of one member, whose key names
    /// the variant and whose value is the content.
    ///
    /// # Errors
    ///
    /// Any other value.
    pub fn arm(self) -> Result<Arm<'t>, Refused> {
        match self.node() {
            Node::Text { .. } | Node::Unescaped { .. } => {
                Ok(Arm::new(self.str()?, None, Holder::Key))
            }
            Node::Object { len: 1, .. } => {
                // The one member: its key, and the value after the key.
                let key = At::new(self.tape, self.index + 1);
                let value = At::new(self.tape, self.index + 2);
                Ok(Arm::new(key.str()?, Some(value), Holder::Key))
            }
            Node::Object { .. }
            | Node::Null
            | Node::True
            | Node::False
            | Node::Unsigned(_)
            | Node::Negative(_)
            | Node::Float(_)
            | Node::Array { .. } => Err(self.expected(Shape::Variant)),
        }
    }
}
